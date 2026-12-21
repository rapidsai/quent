// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generation of per-entity event payload enums.

use proc_macro2::TokenStream;
use quent_schema::{Entity, Identifier, Schema};
use quote::quote;

use crate::{
    DeclarationKind, Error, NameScope, Options, Runtime,
    common::{
        check_unique_idents, derive_attr, doc_attr, doc_attr_or, field_ident, path_name_pascal,
        raw_ident, relative_type_path, type_ident,
    },
    data_type::map_data_type,
};

/// Generates `pub use` statements that make shared types such as `Event` and
/// `EntityRef` available through the generated module.
pub(crate) fn reexports(event_runtime: &Runtime) -> TokenStream {
    let runtime = &event_runtime.events;
    quote! {
        pub use #runtime::{
            AnyEntity, DynamicAttributes, EntityRef, Event, Uuid,
        };
    }
}

/// Returns the Rust name of an entity's event payload enum.
pub(crate) fn entity_event_ident(entity: &Entity) -> syn::Ident {
    raw_ident(format!("{}Event", path_name_pascal(entity.path())))
}

/// Generates a schema entity marker and associates it with its payload type.
pub(crate) fn entity_types(entity: &Entity, event_runtime: &Runtime) -> Result<TokenStream, Error> {
    let marker = raw_ident(path_name_pascal(entity.path()));
    let event = event_type_path(entity, entity.path().namespace())?;
    let marker_doc = format!("Marker type for the `{}` entity.", entity.path());
    let stream_name = entity.path().to_string();
    let runtime = &event_runtime.events;
    let entity_marker = &event_runtime.entity_marker;
    let payload = if extern_type(entity)?.is_some() {
        let mismatch = format!("external EventPayload::NAME must equal `{stream_name}`");
        quote! {
            const _: () = {
                let actual = <#event as #runtime::EventPayload>::NAME.as_bytes();
                let expected = #stream_name.as_bytes();
                assert!(actual.len() == expected.len(), #mismatch);
                let mut index = 0;
                while index < expected.len() {
                    assert!(actual[index] == expected[index], #mismatch);
                    index += 1;
                }
            };
        }
    } else {
        quote! {
            impl #runtime::EventPayload for #event {
                const NAME: &'static str = #stream_name;
            }
        }
    };
    Ok(quote! {
        #[doc = #marker_doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct #marker;

        #payload

        impl #entity_marker for #marker {
            type Payload = #event;
        }
    })
}

/// Generates a payload enum or re-exports the entity's extern type.
pub(crate) fn entity_event_payload_enum(
    schema: &Schema,
    entity: &Entity,
    opts: &Options,
    event_runtime: &Runtime,
) -> Result<TokenStream, Error> {
    check_unique_idents(
        entity
            .events()
            .map(|event| (DeclarationKind::Event, event.name())),
        type_ident,
        || NameScope::Events {
            entity: entity.path().clone(),
        },
    )?;
    for event in entity.events() {
        check_unique_idents(
            event
                .fields()
                .map(|field| (DeclarationKind::Field, field.name())),
            field_ident,
            || NameScope::EventFields {
                entity: entity.path().clone(),
                event: event.name().clone(),
            },
        )?;
    }

    let enum_ident = entity_event_ident(entity);
    if let Some(path) = extern_type(entity)? {
        return Ok(quote! { pub use #path as #enum_ident; });
    }
    let docs = doc_attr_or(
        entity.annotations().docs(),
        &format!("Events emitted by `{}` entities.", entity.path()),
    );
    let derives = derive_attr(
        opts.event_derives,
        opts.debug,
        opts.serde,
        opts.serde,
        event_runtime.serde.as_ref(),
    )?;
    let variants = entity
        .events()
        .map(|event| {
            let variant = type_ident(event.name());
            let variant_docs = doc_attr_or(
                event.annotations().docs(),
                &format!("The `{}` event.", event.name()),
            );
            let fields = event
                .fields()
                .map(|field| {
                    let name = field_ident(field.name());
                    let ty = map_data_type(
                        schema,
                        field.ty(),
                        0,
                        entity.path().namespace(),
                        event_runtime,
                    )?;
                    let field_docs = doc_attr(field.annotations().docs());
                    Ok::<_, Error>(quote! { #field_docs #name: #ty })
                })
                .collect::<Result<Vec<_>, _>>()?;
            if fields.is_empty() {
                Ok(quote! { #variant_docs #variant })
            } else {
                Ok(quote! { #variant_docs #variant { #(#fields),* } })
            }
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok(quote! {
        #docs
        #derives
        pub enum #enum_ident {
            #(#variants),*
        }
    })
}

/// Returns an entity's extern payload type, if present.
///
/// The schema must still define all events and fields of the extern payload
/// type. The extern enum must match their generated names and types and
/// supply the required traits, including `EventPayload` with `NAME` equal to
/// the entity's schema path.
/// It is re-exported under the schema-generated payload name.
///
/// [Typed entity references](struct@quent_ref_target::RefTargetConstraint) require
/// the same Rust marker type in both schemas. Use untyped references when
/// the schemas generate their markers independently.
///
/// # Errors
///
/// Returns [`Error::InvalidExternType`] if the extern payload declaration
/// lacks a valid Rust path. The path must start with `::` or `crate::` and
/// contain no generic arguments.
pub fn extern_type(entity: &Entity) -> Result<Option<syn::Path>, Error> {
    crate::common::parse_extern_type(entity.path(), entity.annotations())
}

/// Returns the extern payload path or the generated path relative to `source_namespace`.
///
/// # Errors
///
/// Returns an error when the entity's extern type declaration is invalid.
pub fn event_type_path(
    entity: &Entity,
    source_namespace: &[Identifier],
) -> Result<TokenStream, Error> {
    Ok(match extern_type(entity)? {
        Some(path) => quote! { #path },
        None => relative_type_path(entity.path(), source_namespace, "Event"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::pretty;
    use quent_schema::{
        Annotations, Cardinality, DataType, Field,
        builder::{AnnotationsBuilder, EntityBuilder, EventBuilder, SchemaBuilder},
        test_utils::{entity, event, field, ident, record_type, schema},
    };

    fn event_src(entity: &Entity) -> String {
        let opts = Options {
            debug: false,
            ..Options::default()
        };
        pretty(
            entity_event_payload_enum(
                &schema("M", [entity.clone()], []),
                entity,
                &opts,
                &crate::tests::runtime(),
            )
            .unwrap(),
        )
    }

    #[test]
    fn data_type_mapping_covers_every_variant() {
        let s = schema(
            "M",
            [entity(
                "E",
                [event(
                    "ev",
                    [
                        field("b", DataType::Bool),
                        field("id", DataType::Uuid),
                        field("text", DataType::String),
                        field("n", DataType::U32),
                        field("opt", DataType::Option(Box::new(DataType::I32))),
                        field("list", DataType::List(Box::new(DataType::String))),
                        field("rec", record_type("SomeRecord")),
                        field("dynrec", DataType::DynamicRecord),
                        field(
                            "eref",
                            DataType::EntityRef {
                                data: None,
                                annotations: Annotations::default(),
                            },
                        ),
                        field(
                            "eref_payload",
                            DataType::EntityRef {
                                data: Some(Box::new(DataType::U64)),
                                annotations: Annotations::default(),
                            },
                        ),
                    ],
                )],
            )],
            [],
        );
        let expected = quote! {
            #[doc = "Events emitted by `E` entities."]
            pub enum EEvent {
                #[doc = "The `ev` event."]
                Ev {
                    b: bool,
                    id: ::quent_events::Uuid,
                    text: String,
                    n: u32,
                    opt: Option<i32>,
                    list: Vec<String>,
                    rec: SomeRecord,
                    dynrec: ::quent_events::DynamicAttributes,
                    eref: ::quent_events::EntityRef<AnyEntity>,
                    eref_payload: ::quent_events::EntityRef<AnyEntity, u64>
                }
            }
        };
        assert_eq!(event_src(s.entities().next().unwrap()), pretty(expected));
    }

    #[test]
    fn docs_annotations_become_doc_attributes() {
        let docs = |text: &str| AnnotationsBuilder::new().with_docs(text).build().unwrap();
        let field_x = Field::new(ident("x"), DataType::U8, docs("field doc"));
        let ev = EventBuilder::new(ident("ev"), Cardinality::Once)
            .with_field(field_x)
            .with_annotations(docs("event doc"))
            .build()
            .unwrap();
        let en = EntityBuilder::new(ident("E"))
            .with_event(ev)
            .with_annotations(docs("entity doc"))
            .build()
            .unwrap();
        let s = SchemaBuilder::new(ident("M"))
            .with_entity(en)
            .build()
            .unwrap();

        let expected = quote! {
            #[doc = "entity doc"]
            pub enum EEvent {
                #[doc = "event doc"]
                Ev {
                    #[doc = "field doc"]
                    x: u8
                }
            }
        };
        assert_eq!(event_src(s.entities().next().unwrap()), pretty(expected));
    }

    #[test]
    fn nested_container_types_recurse() {
        let s = schema(
            "M",
            [entity(
                "E",
                [event(
                    "ev",
                    [
                        field(
                            "nested",
                            DataType::Option(Box::new(DataType::List(Box::new(DataType::Option(
                                Box::new(DataType::U8),
                            ))))),
                        ),
                        field(
                            "nested_lists",
                            DataType::List(Box::new(DataType::List(Box::new(DataType::String)))),
                        ),
                        field(
                            "eref_list",
                            DataType::EntityRef {
                                data: Some(Box::new(DataType::List(Box::new(DataType::String)))),
                                annotations: Annotations::default(),
                            },
                        ),
                    ],
                )],
            )],
            [],
        );
        let expected = quote! {
            #[doc = "Events emitted by `E` entities."]
            pub enum EEvent {
                #[doc = "The `ev` event."]
                Ev {
                    nested: Option<Vec<Option<u8>>>,
                    nested_lists: Vec<Vec<String>>,
                    eref_list: ::quent_events::EntityRef<AnyEntity, Vec<String>>
                }
            }
        };
        assert_eq!(event_src(s.entities().next().unwrap()), pretty(expected));
    }

    #[test]
    fn keyword_and_digit_identifiers_are_handled() {
        let s = schema(
            "M",
            [entity(
                "Sig",
                // event named after a keyword -> Pascal "Type" needs no escape
                [event(
                    "type",
                    [
                        field("u8", DataType::U8),     // digit-safe: stays u8
                        field("type", DataType::U8),   // keyword field -> r#type
                        field("self", DataType::U8),   // un-rawable keyword -> self_
                        field("http2", DataType::U32), // digit-safe: stays http2
                    ],
                )],
            )],
            [],
        );
        let expected = quote! {
            #[doc = "Events emitted by `Sig` entities."]
            pub enum SigEvent {
                #[doc = "The `type` event."]
                Type {
                    u8: u8,
                    r#type: u8,
                    self_: u8,
                    http2: u32
                }
            }
        };
        assert_eq!(event_src(s.entities().next().unwrap()), pretty(expected));
    }
}
