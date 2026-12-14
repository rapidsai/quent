// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generation of model markers and optional combined event enums.

use convert_case::Case;
use proc_macro2::TokenStream;
use quent_schema::Schema;
use quote::quote;
use syn::Ident;

use crate::{
    Declaration, DeclarationKind, Error, NameScope, Options, Runtime,
    common::{
        check_unique_idents, derive_attr, module_ident, path_name_pascal, raw_ident, to_case,
        type_ident,
    },
    events::entity_event_ident,
    events::event_type_path,
    namespace::Namespace,
};

/// Generates the schema's Rust marker type (the "model" marker) at the root
/// namespace.
///
/// When [`Options::combined_event`] is enabled, also produces an enum combining
/// event payloads from this schema namespace and its nested namespaces.
pub(crate) fn generate(
    schema: &Schema,
    namespace: &Namespace<'_>,
    opts: &Options,
    event_runtime: &Runtime,
) -> Result<TokenStream, Error> {
    let model = generate_model(schema, namespace, event_runtime)?;
    let combined =
        if opts.combined_event && (namespace.path().is_empty() || namespace.has_entities()) {
            generate_combined(schema, namespace, opts, event_runtime)?
        } else {
            quote! {}
        };

    Ok(quote! {
        #combined
        #model
    })
}

/// Generates an enum that can hold event payloads from a schema namespace and
/// its nested namespaces, with conversions from their payload enums.
fn generate_combined(
    schema: &Schema,
    namespace: &Namespace<'_>,
    opts: &Options,
    event_runtime: &Runtime,
) -> Result<TokenStream, Error> {
    check_unique_idents(
        namespace
            .entities()
            .iter()
            .map(|entity| (DeclarationKind::Entity, entity.path().name()))
            .chain(
                namespace
                    .children_with_entities()
                    .filter_map(|child| child.path().last())
                    .map(|segment| (DeclarationKind::Namespace, segment)),
            ),
        type_ident,
        || NameScope::CombinedEventVariants {
            namespace: namespace.path().to_vec(),
        },
    )?;
    let event = event_ident(schema, namespace);
    if let Some(entity) = namespace
        .entities()
        .iter()
        .find(|entity| entity_event_ident(entity) == event)
    {
        let second = match namespace.path().last() {
            Some(name) => Declaration {
                kind: DeclarationKind::Namespace,
                name: name.clone(),
            },
            None => Declaration {
                kind: DeclarationKind::Model,
                name: schema.name().clone(),
            },
        };
        return Err(Error::NameCollision {
            scope: Box::new(NameScope::Types {
                namespace: namespace.path().to_vec(),
            }),
            first: Declaration {
                kind: DeclarationKind::Entity,
                name: entity.path().name().clone(),
            },
            second,
            generated: event.to_string(),
        });
    }
    let docs = if namespace.path().is_empty() {
        format!("Events emitted by the `{}` model.", schema.name())
    } else {
        let path = namespace
            .path()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("::");
        format!("Events emitted by entities in the `{path}` namespace.")
    };
    let derives = derive_attr(
        opts.event_derives,
        opts.debug,
        opts.serde,
        opts.serde,
        event_runtime.serde.as_ref(),
    )?;

    let entity_variants = namespace
        .entities()
        .iter()
        .map(|entity| {
            let variant = raw_ident(path_name_pascal(entity.path()));
            let event = event_type_path(entity, namespace.path())?;
            Ok::<_, Error>(quote! { #variant(#event) })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let child_variants = namespace.children_with_entities().map(|child| {
        let segment = child
            .path()
            .last()
            .expect("child namespaces extend their parent");
        let variant = raw_ident(to_case(segment, Case::Pascal));
        let module = module_ident(segment);
        let child_event = event_ident(schema, child);
        quote! { #variant(#module::#child_event) }
    });

    let entity_conversions = namespace
        .entities()
        .iter()
        .map(|entity| {
            let variant = raw_ident(path_name_pascal(entity.path()));
            let source = event_type_path(entity, namespace.path())?;
            Ok::<_, Error>(quote! {
                impl ::core::convert::From<#source> for #event {
                    fn from(event: #source) -> Self {
                        Self::#variant(event)
                    }
                }
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut child_conversions = Vec::new();
    for child in namespace.children_with_entities() {
        let segment = child
            .path()
            .last()
            .expect("child namespaces extend their parent");
        let variant = raw_ident(to_case(segment, Case::Pascal));
        let module = module_ident(segment);
        let child_event = event_ident(schema, child);
        let child_event_path = quote! { #module::#child_event };

        child_conversions.push(quote! {
            impl ::core::convert::From<#child_event_path> for #event {
                fn from(event: #child_event_path) -> Self {
                    Self::#variant(event)
                }
            }
        });
        for entity in child.all_entities() {
            let source = event_type_path(entity, namespace.path())?;
            child_conversions.push(quote! {
                impl ::core::convert::From<#source> for #event {
                    fn from(event: #source) -> Self {
                        Self::#variant(#child_event_path::from(event))
                    }
                }
            });
        }
        for descendant in child.descendants_with_entities() {
            let source = relative_event_path(schema, descendant, namespace);
            child_conversions.push(quote! {
                impl ::core::convert::From<#source> for #event {
                    fn from(event: #source) -> Self {
                        Self::#variant(#child_event_path::from(event))
                    }
                }
            });
        }
    }

    let model_combined = if namespace.path().is_empty() {
        let model = raw_ident(to_case(schema.name(), Case::Pascal));
        let runtime = &event_runtime.events;
        quote! {
            impl #runtime::CombinedEventModel for #model {
                type CombinedEvent = #event;
            }
        }
    } else {
        quote! {}
    };

    Ok(quote! {
        #[doc = #docs]
        #derives
        pub enum #event {
            #(#entity_variants,)*
            #(#child_variants,)*
        }

        #(#entity_conversions)*
        #(#child_conversions)*
        #model_combined
    })
}

/// Generates the model marker with its schema name and build metadata.
///
/// Returns no code for nested schema namespaces.
fn generate_model(
    schema: &Schema,
    namespace: &Namespace<'_>,
    event_runtime: &Runtime,
) -> Result<TokenStream, Error> {
    if !namespace.path().is_empty() {
        return Ok(quote! {});
    }

    let model = raw_ident(to_case(schema.name(), Case::Pascal));
    let model_name = schema.name().to_string();
    let model_docs = format!("The `{model_name}` model.");
    let runtime = &event_runtime.events;
    let build_info = &event_runtime.build_info;
    let mut bytes = Vec::new();
    schema
        .write_binary(&mut bytes)
        .map_err(Error::SchemaSerialization)?;
    let schema_bytes = proc_macro2::Literal::byte_string(&bytes);
    Ok(quote! {
        #[doc = #model_docs]
        pub struct #model;

        impl #runtime::EventModel for #model {
            fn schema() -> &'static #runtime::Schema {
                static SCHEMA: ::std::sync::LazyLock<#runtime::Schema> =
                    ::std::sync::LazyLock::new(|| {
                        #runtime::Schema::read_binary(#schema_bytes.as_slice())
                            .expect("runtime failed to deserialize schema serialized at build time")
                    });
                &SCHEMA
            }
        }

        impl #build_info::ModelSource for #model {
            fn package() -> &'static str {
                env!("CARGO_PKG_NAME")
            }

            fn source() -> #build_info::BuildInfo {
                #build_info::source_or_quent(
                    env!("CARGO_PKG_VERSION"),
                    option_env!("QUENT_SOURCE_REMOTE"),
                    option_env!("QUENT_SOURCE_COMMIT"),
                    option_env!("QUENT_SOURCE_BRANCH"),
                    option_env!("QUENT_SOURCE_DIRTY"),
                    option_env!("QUENT_SOURCE_BUILT_AT"),
                )
            }
        }
    })
}

/// Returns the Rust name of a schema namespace's combined event payload enum.
fn event_ident(schema: &Schema, namespace: &Namespace<'_>) -> Ident {
    let name = namespace.path().last().unwrap_or_else(|| schema.name());
    raw_ident(format!("{}Event", to_case(name, Case::Pascal)))
}

/// Returns a Rust path to a schema namespace's combined event payload enum,
/// relative to an ancestor schema namespace.
fn relative_event_path(
    schema: &Schema,
    namespace: &Namespace<'_>,
    ancestor: &Namespace<'_>,
) -> TokenStream {
    let modules = namespace.path()[ancestor.path().len()..]
        .iter()
        .map(module_ident);
    let event = event_ident(schema, namespace);
    quote! { #(#modules::)* #event }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::pretty;
    use quent_schema::{
        builder::SchemaBuilder,
        test_utils::{entity, event, record},
    };

    fn options() -> Options {
        Options {
            combined_event: true,
            ..Options::default()
        }
    }

    #[test]
    fn generates_namespace_events_and_transitive_conversions() {
        let schema = SchemaBuilder::try_new("Demo")
            .unwrap()
            .with_entity(entity("Root", [event("created", [])]))
            .with_entity(entity("Foo::Query", [event("created", [])]))
            .with_entity(entity("Foo::Nested::Task", [event("created", [])]))
            .build()
            .unwrap();
        let namespaces = Namespace::root(&schema);

        let root =
            pretty(generate(&schema, &namespaces, &options(), &crate::tests::runtime()).unwrap());
        let foo = pretty(
            generate(
                &schema,
                &namespaces.children()[0],
                &options(),
                &crate::tests::runtime(),
            )
            .unwrap(),
        );

        assert!(root.contains("pub enum DemoEvent"));
        assert!(root.contains("Foo(foo::FooEvent)"));
        assert!(root.contains("impl ::core::convert::From<foo::QueryEvent> for DemoEvent"));
        assert!(root.contains("impl ::core::convert::From<foo::nested::TaskEvent> for DemoEvent"));
        assert!(
            root.contains("impl ::core::convert::From<foo::nested::NestedEvent> for DemoEvent")
        );
        assert!(foo.contains("pub enum FooEvent"));
        assert!(foo.contains("Query(QueryEvent)"));
        assert!(foo.contains("Nested(nested::NestedEvent)"));
    }

    #[test]
    fn skips_record_only_child_namespaces() {
        let schema = SchemaBuilder::try_new("Demo")
            .unwrap()
            .with_record(record("Metadata::Entry", []))
            .build()
            .unwrap();
        let namespaces = Namespace::root(&schema);

        let root =
            pretty(generate(&schema, &namespaces, &options(), &crate::tests::runtime()).unwrap());
        let metadata = pretty(
            generate(
                &schema,
                &namespaces.children()[0],
                &options(),
                &crate::tests::runtime(),
            )
            .unwrap(),
        );

        assert!(root.contains("pub enum DemoEvent"));
        assert!(!metadata.contains("MetadataEvent"));
    }

    #[test]
    fn generates_model_without_combined_by_default() {
        let schema = SchemaBuilder::try_new("Demo").unwrap().build().unwrap();
        let namespaces = Namespace::root(&schema);

        let root = pretty(
            generate(
                &schema,
                &namespaces,
                &Options::default(),
                &crate::tests::runtime(),
            )
            .unwrap(),
        );

        assert!(root.contains("pub struct Demo"));
        assert!(root.contains("impl ::quent_events::EventModel for Demo"));
        assert!(!root.contains("DemoEvent"));
        assert!(!root.contains("impl ::quent_events::CombinedEventModel for Demo"));
    }
}
