// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generation of resource markers, handles, and claims.

use std::collections::{BTreeMap, HashMap};

use proc_macro2::TokenStream;
use quent_events_build::common::{module_ident, relative_type_path, type_ident};
use quent_ref_target::RefTarget;
use quent_resource::{CapacityKind, Resource};
use quent_schema::{Annotations, DataType, Entity, Event, Field, Identifier, Path, Record, Schema};
use quote::quote;

use crate::GenerateError;

use super::{fsm, handles};

const UNIT_CAPACITY: &str = "unit";

pub(crate) struct Resources<'a> {
    schema: &'a Schema,
    roles: HashMap<&'a Path, Resource>,
}

impl<'a> Resources<'a> {
    pub(crate) fn new(schema: &'a Schema) -> Self {
        let roles = schema
            .entities()
            .map(|entity| (entity.path(), entity.annotations()))
            .chain(
                schema
                    .records()
                    .map(|record| (record.path(), record.annotations())),
            )
            .filter_map(|(path, annotations)| {
                Resource::try_from_annotations(annotations)
                    .expect("resource annotations were validated")
                    .map(|resource| (path, resource))
            })
            .collect();
        Self { schema, roles }
    }

    pub(crate) fn generate_markers(&self) -> TokenStream {
        self.schema
            .entities()
            .filter_map(|entity| {
                let capacities = self.roles.get(entity.path())?.capacities()?;
                let capacity_decls = if capacities.len() == 0 {
                    vec![capacity_decl(
                        UNIT_CAPACITY,
                        CapacityKind::Occupancy,
                        quote! { Fixed(1) },
                    )]
                } else {
                    capacities
                        .map(|(name, capacity)| {
                            let bound = if capacity.is_bounded() {
                                quote! { Recorded }
                            } else {
                                quote! { Unbounded }
                            };
                            capacity_decl(name.as_ref(), capacity.kind(), bound)
                        })
                        .collect()
                };
                let marker = relative_type_path(entity.path(), &[], "");
                Some(quote! {
                    impl ::quent_store::resource::ResourceMarker for #marker {
                        const CAPACITIES: &'static [::quent_store::resource::CapacityDecl] =
                            &[#(#capacity_decls),*];
                    }
                })
            })
            .collect()
    }

    pub(super) fn is_resource(&self, entity: &Entity) -> bool {
        matches!(self.roles.get(entity.path()), Some(Resource::Definition(_)))
    }

    pub(super) fn generate(
        &self,
        entity: &Entity,
        namespace: &[Identifier],
        marker: &TokenStream,
        payload: &TokenStream,
    ) -> Result<TokenStream, GenerateError> {
        if self.roles.is_empty() {
            return Ok(TokenStream::new());
        }
        let fields = entity
            .events()
            .flat_map(|event| {
                event
                    .fields()
                    .filter_map(move |field| self.record_field(field).map(|field| (event, field)))
            })
            .collect::<Vec<_>>();
        let bounds = self.generate_handle(entity, &fields, marker, payload)?;
        let claims = self.generate_claims(entity, &fields, namespace)?;
        Ok(quote! { #bounds #claims })
    }

    fn record_field<'s>(&'s self, field: &'s Field) -> Option<RecordField<'s>> {
        let mut wrappers = Vec::new();
        let mut ty = field.ty();
        loop {
            let (wrapper, inner) = match ty {
                DataType::Option(inner) | DataType::List(inner) => (Wrapper::Collection, inner),
                DataType::EntityRef {
                    data: Some(inner),
                    annotations,
                } => (Wrapper::Reference(annotations), inner),
                DataType::Record(path) => {
                    return Some(RecordField {
                        field,
                        record: self.schema.record(path)?,
                        role: self.roles.get(path)?,
                        wrappers,
                    });
                }
                _ => return None,
            };
            wrappers.push(wrapper);
            ty = inner;
        }
    }

    fn generate_handle(
        &self,
        entity: &Entity,
        fields: &[(&Event, RecordField<'_>)],
        marker: &TokenStream,
        payload: &TokenStream,
    ) -> Result<TokenStream, GenerateError> {
        if !self.is_resource(entity) {
            return Ok(TokenStream::new());
        }

        let mut updates = Vec::new();
        let multiple_events = entity.events().count() > 1;
        for (event, field) in fields {
            if !matches!(field.role, Resource::Bounds { .. }) {
                continue;
            }
            let variant = type_ident(event.name());
            let member = module_ident(field.field.name());
            let value = quote! { #payload::#variant { #member, .. } };
            let other = multiple_events.then(|| quote! { _ => ::core::option::Option::None, });
            let input = quote! {
                (match &event.data {
                    #value => ::core::option::Option::Some(#member),
                    #other
                }).into_iter()
            };
            let records = project(input, &field.wrappers);
            let values = quantities(field.record, |capacity, value| {
                quote! { ::quent_store::resource::BoundUpdate { timestamp, capacity: #capacity, value: #value } }
            })?;
            updates.push(quote! {
                #records.flat_map(move |record| [#(#values),*].into_iter().flatten())
            });
        }

        let bound_updates = (!updates.is_empty()).then(|| {
            let updates = chain_iterators(&updates);
            quote! {
                fn bound_updates(events: &[::quent_store::Timestamped<#payload>]) -> impl Iterator<Item = ::quent_store::resource::BoundUpdate> + '_ {
                    events.iter().flat_map(|event| {
                        let timestamp = event.timestamp;
                        #updates
                    })
                }
            }
        });
        Ok(quote! {
            impl ::quent_store::resource::native::NativeResourceMarker for #marker {
                #bound_updates
            }
        })
    }

    fn generate_claims(
        &self,
        entity: &Entity,
        fields: &[(&Event, RecordField<'_>)],
        namespace: &[Identifier],
    ) -> Result<TokenStream, GenerateError> {
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for (event, field) in fields {
            if let Resource::Usage { resource } = field.role {
                groups
                    .entry(resource.to_string())
                    .or_default()
                    .push((resource, *event, field));
            }
        }

        let transition = fsm::ident(entity);
        let mut implementations = TokenStream::new();
        for fields in groups.values() {
            let resource = fields[0].0;
            let marker = relative_type_path(resource, namespace, "");
            let unit = self.roles[resource]
                .capacities()
                .expect("usage names a resource definition")
                .len()
                == 0;
            let capacity_count = if unit {
                1
            } else {
                fields
                    .iter()
                    .map(|(_, _, field)| field.record.fields().count())
                    .max()
                    .unwrap()
            };
            let mut claims = Vec::new();
            for (_, event, field) in fields {
                claims.push(claim(entity, event, field, resource, unit, capacity_count)?);
            }
            let claims = chain_iterators(&claims);
            implementations.extend(quote! {
                impl ::quent_store::resource::ResourceClaims<#marker> for #transition<'_> {
                    type Claim<'a> = ::quent_store::resource::native::NativeResourceClaim<#marker, #capacity_count>
                    where Self: 'a;

                    fn claims(&self) -> impl Iterator<
                        Item = <Self as ::quent_store::resource::ResourceClaims<#marker>>::Claim<'_>,
                    > {
                        #claims
                    }
                }
            });
        }
        Ok(implementations)
    }
}

struct RecordField<'a> {
    field: &'a Field,
    record: &'a Record,
    role: &'a Resource,
    wrappers: Vec<Wrapper<'a>>,
}

enum Wrapper<'a> {
    Collection,
    Reference(&'a Annotations),
}

fn capacity_decl(name: &str, kind: CapacityKind, bound: TokenStream) -> TokenStream {
    let kind = match kind {
        CapacityKind::Occupancy => quote! { Occupancy },
        CapacityKind::Rate => quote! { Rate },
    };
    quote! {
        ::quent_store::resource::CapacityDecl {
            name: #name,
            kind: ::quent_store::resource::CapacityKind::#kind,
            bound: ::quent_store::resource::CapacityBound::#bound,
        }
    }
}

fn project(mut values: TokenStream, wrappers: &[Wrapper<'_>]) -> TokenStream {
    for wrapper in wrappers {
        values = match wrapper {
            Wrapper::Collection => quote! { #values.flatten() },
            Wrapper::Reference(_) => quote! { #values.map(|reference| &reference.data) },
        };
    }
    values
}

fn chain_iterators(iterators: &[TokenStream]) -> TokenStream {
    match iterators {
        [] => quote! { ::core::iter::empty() },
        [iterator] => iterator.clone(),
        _ => {
            // An unusually large number of fields can exhaust rustc's trait
            // recursion limit with a linear chain. Balancing keeps nesting
            // logarithmic.
            let (left, right) = iterators.split_at(iterators.len() / 2);
            let left = chain_iterators(left);
            let right = chain_iterators(right);
            quote! { #left.chain(#right) }
        }
    }
}

fn claim(
    entity: &Entity,
    event: &Event,
    field: &RecordField<'_>,
    resource: &Path,
    unit: bool,
    capacity_count: usize,
) -> Result<TokenStream, GenerateError> {
    // The closest encompassing reference supplies the ID for this usage record.
    let (index, annotations) = field
        .wrappers
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, wrapper)| match wrapper {
            Wrapper::Reference(annotations) => Some((index, *annotations)),
            Wrapper::Collection => None,
        })
        .expect("a usage record is carried by a reference");
    if let Some(target) = RefTarget::from_annotations(annotations)
        && target.as_ref() != resource
    {
        return Err(GenerateError::ResourceClaimTargetMismatch {
            location: format!("{}::{}.{}", entity.path(), event.name(), field.field.name()),
            target: target.as_ref().to_string(),
            resource: resource.to_string(),
        });
    }

    let variant = type_ident(event.name());
    let accessor = handles::field_accessor_ident(field.field.name(), true);
    let input = quote! {
        (match self {
            Self::#variant(handle) => ::core::option::Option::Some(handle.#accessor()),
            _ => ::core::option::Option::None,
        }).into_iter()
    };
    let references = project(input, &field.wrappers[..index]);
    let mut values = if unit {
        vec![quote! {
            ::core::option::Option::Some(::quent_store::resource::CapacityValue { capacity: #UNIT_CAPACITY, value: 1 })
        }]
    } else {
        quantities(field.record, |capacity, value| {
            quote! { ::quent_store::resource::CapacityValue { capacity: #capacity, value: #value } }
        })?
    };
    let record = if values.is_empty() || unit {
        quote! { _record }
    } else {
        quote! { record }
    };
    values.resize_with(capacity_count, || quote! { ::core::option::Option::None });
    let new_claim = quote! {
        ::quent_store::resource::native::NativeResourceClaim::new(
            ::quent_store::Id::new(reference.target),
            [#(#values),*],
        )
    };
    let data_wrappers = &field.wrappers[index + 1..];
    if data_wrappers.is_empty() {
        Ok(quote! {
            #references.map(|reference| {
                let #record = &reference.data;
                #new_claim
            })
        })
    } else {
        let records = project(
            quote! { ::core::iter::once(&reference.data) },
            data_wrappers,
        );
        Ok(quote! {
            #references.flat_map(|reference| #records.map(move |#record| #new_claim))
        })
    }
}

fn quantities(
    record: &Record,
    output: impl Fn(&str, TokenStream) -> TokenStream,
) -> Result<Vec<TokenStream>, GenerateError> {
    record
        .fields()
        .map(|field| {
            let name = field.name().to_string();
            let member = module_ident(field.name());
            let mut ty = field.ty();
            let mut optional_depth = 0;
            while let DataType::Option(inner) = ty {
                optional_depth += 1;
                ty = inner;
            }
            let scalar = if optional_depth == 0 {
                quote! { record.#member }
            } else {
                quote! { *value }
            };
            let value = match ty {
                DataType::U64 => scalar,
                DataType::U8 | DataType::U16 | DataType::U32 => {
                    quote! { ::core::primitive::u64::from(#scalar) }
                }
                _ => {
                    return Err(GenerateError::InvalidResourceQuantity {
                        record: record.path().clone(),
                        field: field.name().clone(),
                    });
                }
            };
            let output = output(&name, value);
            if optional_depth == 0 {
                Ok(quote! { ::core::option::Option::Some(#output) })
            } else {
                let wrappers = (0..optional_depth)
                    .map(|_| Wrapper::Collection)
                    .collect::<Vec<_>>();
                let values = project(quote! { ::core::iter::once(&record.#member) }, &wrappers);
                Ok(quote! { #values.map(|value| #output).next() })
            }
        })
        .collect()
}
