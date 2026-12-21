// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generation of per-entity instrumentation handles.

use convert_case::Case;
use proc_macro2::{Literal, TokenStream};
use quent_events_build::event_type_path;
use quent_schema::{Cardinality, DataType, Entity, Event, Schema};
use quote::quote;

use super::marker_ident;
use crate::{
    GenerateError,
    common::{doc_attr_or, raw_ident, relative_root_type, to_case},
};
use quent_events_build::data_type::map_data_type;

mod fsm;

pub(crate) use fsm::MAX_FSM_STATES;

/// The maximum once-events an ordinary entity may declare: one bit per event
/// in the handle's `u64` once-flag word.
pub(crate) const MAX_ONCE_EVENTS: usize = u64::BITS as usize;

pub(super) struct GeneratedHandle {
    pub(super) tokens: TokenStream,
    pub(super) associated_type: TokenStream,
}

pub(super) fn fsm_handle_type(schema: &Schema) -> TokenStream {
    fsm::handle_type(schema)
}

/// Generates entity-specific methods on the generic handle.
pub(super) fn entity_handle(
    schema: &Schema,
    entity: &Entity,
    timestamped_methods: bool,
) -> Result<GeneratedHandle, GenerateError> {
    if let Some(handle) = fsm::entity_handle(schema, entity, timestamped_methods)? {
        return Ok(handle);
    }
    let handle_ty = relative_root_type("Handle", entity.path().namespace());
    Ok(GeneratedHandle {
        tokens: ordinary_handle(schema, entity, timestamped_methods)?,
        associated_type: quote! { #handle_ty<Self> },
    })
}

fn ordinary_handle(
    schema: &Schema,
    entity: &Entity,
    timestamped_methods: bool,
) -> Result<TokenStream, GenerateError> {
    let event_ty = event_type_path(entity, entity.path().namespace())?;
    let marker_ty = marker_ident(entity);
    let handle_ty = relative_root_type("Handle", entity.path().namespace());

    let once_count = entity
        .events()
        .filter(|event| event.cardinality() == Cardinality::Once)
        .count();
    if once_count > MAX_ONCE_EVENTS {
        return Err(GenerateError::TooManyOnceEvents {
            entity: entity.path().clone(),
            count: once_count,
        });
    }

    // Once-events claim successive bits of the handle's flag word, in
    // declaration order; multi-events route straight through `emit`.
    let mut once_bit = 0u32;
    let methods = entity
        .events()
        .map(|event| {
            let method = raw_ident(to_case(event.name(), Case::Snake));
            let method_at = raw_ident(format!("{}_at", to_case(event.name(), Case::Snake)));
            let variant = raw_ident(to_case(event.name(), Case::Pascal));
            let fallback = match event.cardinality() {
                Cardinality::Once => format!(
                    "Emit the once-cardinality `{}` event for this instance.",
                    event.name()
                ),
                Cardinality::Multi => {
                    format!("Emit a `{}` event for this instance.", event.name())
                }
            };
            let docs = doc_attr_or(event.annotations().docs(), &fallback);
            let at_docs = timestamped_docs(&docs);

            let params = event_params(schema, entity, event, None)?;
            let fields = event_fields(event, None);
            let construct = event_construct(&event_ty, &variant, &fields);

            Ok(match event.cardinality() {
                Cardinality::Once => {
                    let bit = Literal::u32_unsuffixed(once_bit);
                    once_bit += 1;
                    let event_name = event.name().to_string();
                    let emitted_method =
                        raw_ident(format!("{}_emitted", to_case(event.name(), Case::Snake)));
                    let emitted_doc = format!(
                        "Whether the once-cardinality `{}` event has already been emitted \
                         for this instance.",
                        event.name()
                    );
                    let timestamped = timestamped_methods.then(|| {
                        quote! {
                            #at_docs
                            pub fn #method_at(
                                &mut self,
                                timestamp_ns: u64,
                                #(#params),*
                            ) -> ::core::result::Result<(), ::quent_instrumentation::HandleError> {
                                self.inner.emit_once_at::<#bit>(#event_name, timestamp_ns, #construct)
                            }
                        }
                    });
                    quote! {
                        #docs
                        pub fn #method(
                            &mut self,
                            #(#params),*
                        ) -> ::core::result::Result<(), ::quent_instrumentation::HandleError> {
                            self.inner.emit_once::<#bit>(#event_name, #construct)
                        }

                        #timestamped

                        #[doc = #emitted_doc]
                        pub fn #emitted_method(&self) -> bool {
                            self.inner.is_emitted::<#bit>()
                        }
                    }
                }
                Cardinality::Multi => {
                    let timestamped = timestamped_methods.then(|| {
                        quote! {
                            #at_docs
                            pub fn #method_at(
                                &self,
                                timestamp_ns: u64,
                                #(#params),*
                            ) -> ::core::result::Result<(), ::quent_instrumentation::HandleError> {
                                self.inner.emit_at(timestamp_ns, #construct);
                                ::core::result::Result::Ok(())
                            }
                        }
                    });
                    quote! {
                        #docs
                        pub fn #method(
                            &self,
                            #(#params),*
                        ) -> ::core::result::Result<(), ::quent_instrumentation::HandleError> {
                            self.inner.emit(#construct);
                            ::core::result::Result::Ok(())
                        }

                        #timestamped
                    }
                }
            })
        })
        .collect::<Result<Vec<_>, GenerateError>>()?;

    Ok(quote! {
        impl #handle_ty<#marker_ty> {
            #(#methods)*
        }
    })
}

/// Documents an `_at` method with its untimestamped counterpart's `docs`
/// followed by the meaning of `timestamp_ns`.
fn timestamped_docs(docs: &TokenStream) -> TokenStream {
    quote! {
        #docs
        ///
        /// `timestamp_ns` is the absolute event time in nanoseconds since the
        /// Unix epoch. It must use the same time domain as other events in the
        /// trace; a raw monotonic-clock value or process-relative duration is
        /// not valid. Quent stores the value unchanged and does not validate,
        /// synchronize, or correct it.
    }
}

fn event_params(
    schema: &Schema,
    entity: &Entity,
    event: &Event,
    omitted_field: Option<&str>,
) -> Result<Vec<TokenStream>, GenerateError> {
    event
        .fields()
        .filter(|field| omitted_field.is_none_or(|omitted| field.name() != omitted))
        .map(|field| {
            let name = raw_ident(to_case(field.name(), Case::Snake));
            let ty = if matches!(field.ty(), DataType::String) {
                quote! { impl ::core::convert::Into<::std::string::String> }
            } else {
                map_data_type(
                    schema,
                    field.ty(),
                    0,
                    entity.path().namespace(),
                    &crate::event_runtime(),
                )?
            };
            Ok(quote! { #name: #ty })
        })
        .collect()
}

fn event_fields(event: &Event, replaced_field: Option<(&str, &TokenStream)>) -> Vec<TokenStream> {
    event
        .fields()
        .map(|field| {
            let name = raw_ident(to_case(field.name(), Case::Snake));
            match replaced_field.filter(|(replaced, _)| field.name() == *replaced) {
                Some((_, replacement)) => quote! { #name: #replacement },
                None if matches!(field.ty(), DataType::String) => quote! { #name: #name.into() },
                None => quote! { #name },
            }
        })
        .collect()
}

fn event_construct(
    event_ty: &TokenStream,
    variant: &syn::Ident,
    fields: &[TokenStream],
) -> TokenStream {
    if fields.is_empty() {
        quote! { #event_ty::#variant }
    } else {
        quote! { #event_ty::#variant { #(#fields),* } }
    }
}

#[cfg(test)]
mod tests {
    use quent_schema::{
        Cardinality, DataType,
        builder::{AnnotationsBuilder, EntityBuilder, EventBuilder},
        test_utils::field,
    };

    use super::ordinary_handle;
    use crate::pretty;

    fn source(entity: &quent_schema::Entity, timestamped_methods: bool) -> String {
        let schema = quent_schema::test_utils::schema("Demo", [entity.clone()], []);
        pretty(ordinary_handle(&schema, entity, timestamped_methods).unwrap())
    }

    #[test]
    fn schema_docs_apply_to_regular_and_timestamped_methods() {
        for cardinality in [Cardinality::Once, Cardinality::Multi] {
            let annotations = AnnotationsBuilder::new()
                .with_docs("Application-defined event documentation.")
                .build()
                .unwrap();
            let event = EventBuilder::try_new("updated", cardinality)
                .unwrap()
                .with_annotations(annotations)
                .build()
                .unwrap();
            let entity = EntityBuilder::try_new("Resource")
                .unwrap()
                .with_event(event)
                .build()
                .unwrap();

            let source = source(&entity, true);
            assert_eq!(
                source
                    .matches("Application-defined event documentation.")
                    .count(),
                2
            );
            assert_eq!(
                source
                    .matches("`timestamp_ns` is the absolute event time")
                    .count(),
                1
            );
            assert!(source.contains("a raw monotonic-clock value"));
            assert!(source.contains("Quent stores the value unchanged"));
            assert!(source.contains("pub fn updated_at("));
            assert!(!source.contains("must not precede"));
        }
    }

    #[test]
    fn timestamped_methods_share_the_runtime_primitive_of_their_cardinality() {
        let entity = EntityBuilder::try_new("Resource")
            .unwrap()
            .with_event(
                EventBuilder::try_new("created", Cardinality::Once)
                    .unwrap()
                    .with_field(field("size", DataType::U64))
                    .with_field(field("name", DataType::String))
                    .build()
                    .unwrap(),
            )
            .with_event(
                EventBuilder::try_new("updated", Cardinality::Multi)
                    .unwrap()
                    .with_field(field("name", DataType::String))
                    .build()
                    .unwrap(),
            )
            .build()
            .unwrap();

        let source = source(&entity, true);
        assert!(source.contains("Emit the once-cardinality `created` event for this instance."));
        let source = source.split_whitespace().collect::<String>();
        assert_eq!(
            source
                .matches("name:impl::core::convert::Into<::std::string::String>")
                .count(),
            4
        );
        assert_eq!(source.matches("name:name.into()").count(), 4);
        assert!(source.contains("pubfncreated_at(&mutself,timestamp_ns:u64,size:u64,"));
        assert!(source.contains(
            "self.inner.emit_once_at::<0,>(\"created\",timestamp_ns,ResourceEvent::Created"
        ));
        assert!(source.contains("pubfnupdated_at(&self,timestamp_ns:u64,"));
        assert!(source.contains("self.inner.emit_at(timestamp_ns,ResourceEvent::Updated"));
    }

    #[test]
    fn timestamped_methods_are_opt_in() {
        let entity = EntityBuilder::try_new("Resource")
            .unwrap()
            .with_event(
                EventBuilder::try_new("created", Cardinality::Once)
                    .unwrap()
                    .build()
                    .unwrap(),
            )
            .with_event(
                EventBuilder::try_new("updated", Cardinality::Multi)
                    .unwrap()
                    .build()
                    .unwrap(),
            )
            .build()
            .unwrap();

        let source = source(&entity, false);
        assert!(source.contains("pub fn created("));
        assert!(source.contains("pub fn updated("));
        assert!(!source.contains("_at("));
        assert!(!source.contains("timestamp_ns"));
    }
}
