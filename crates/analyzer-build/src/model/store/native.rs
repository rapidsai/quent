// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generation of model-wide native entity stores.

use proc_macro2::TokenStream;
use quent_events_build::common::{module_ident, path_name_pascal, relative_type_path, type_ident};
use quent_schema::Schema;
use quote::quote;

use crate::GenerateError;

/// Native model-store declaration, construction, and entity access fragments.
pub(super) struct NativeModelStoreCode {
    pub(super) store_type_def: TokenStream,
    pub(super) store_impl: TokenStream,
    pub(super) entity_store_impls: TokenStream,
}

/// Generates a native model store, rejecting conflicts with existing type names.
pub(super) fn generate(
    schema: &Schema,
    events: &syn::File,
    combined_event: bool,
) -> Result<NativeModelStoreCode, GenerateError> {
    let model = type_ident(schema.name());
    let name = quote::format_ident!("{}Store", model.to_string().trim_start_matches("r#"));
    if events
        .items
        .iter()
        .filter_map(crate::entities::namespaces::ident)
        .any(|ident| ident == &name)
    {
        return Err(GenerateError::EntityEventsNameConflict {
            name: name.to_string(),
            first: "existing generated type or namespace".into(),
            second: "model-wide entity store".into(),
        });
    }
    let markers = schema
        .entities()
        .map(|entity| relative_type_path(entity.path(), &[], ""))
        .collect::<Vec<_>>();
    let generate_ref_tree = crate::entities::ref_tree::uses_constraint(schema);
    let fields = crate::model::entity_names(schema);
    let from_events = combined_event.then(|| generate_from_events(schema, &markers, &fields));
    let build_ref_tree_index = generate_ref_tree.then(|| {
        quote! {
            /// Builds a relationship index from the loaded entities.
            ///
            /// For each entity, the earliest event with a tree-forming parent
            /// reference determines its parent. Later declarations are ignored.
            /// An entity with no recorded parent appears in the index's roots,
            /// even if its entity type has a parent type in the schema.
            ///
            /// # Errors
            ///
            /// Returns an error if entity IDs overlap across types, or a
            /// recorded parent is absent from the store or has the wrong type.
            pub fn build_ref_tree_index(&self) -> ::quent_analyzer::Result<::quent_analyzer::ref_tree::RefTreeIndex> {
                let mut index = ::quent_analyzer::RefTreeIndexBuilder::default();
                #(self.#fields.index_ref_tree(&mut index)?;)*
                index.build().map_err(::quent_analyzer::Error::from)
            }
        }
    });
    let implementations = markers.iter().zip(&fields).map(|(marker, field)| quote! {
        impl ::quent_analyzer::entity::EntityStore<#marker> for #name {
            type Error = ::quent_analyzer::Error;
            type Handle<'a> = &'a ::quent_analyzer::entity::native::NativeEntity<#marker>;

            fn entity_ids(&self) -> ::quent_analyzer::Result<impl Iterator<Item = ::quent_analyzer::entity::Id<#marker>>> {
                ::quent_analyzer::entity::EntityStore::entity_ids(&self.#field)
            }

            fn entities(&self) -> ::quent_analyzer::Result<impl Iterator<Item = Self::Handle<'_>>> {
                ::quent_analyzer::entity::EntityStore::entities(&self.#field)
            }

            fn entity(&self, id: impl Into<::quent_analyzer::entity::Id<#marker>>) -> ::quent_analyzer::Result<Option<Self::Handle<'_>>> {
                ::quent_analyzer::entity::EntityStore::entity(&self.#field, id)
            }
        }

        impl ::quent_analyzer::entity::BorrowedEventSequenceStore<#marker> for #name {
            fn event_sequence(&self, id: ::quent_analyzer::entity::Id<#marker>) -> ::quent_analyzer::Result<&::quent_analyzer::entity::sequence::EventSequence<#marker>> {
                ::quent_analyzer::entity::BorrowedEventSequenceStore::event_sequence(&self.#field, id)
            }
        }

        impl ::quent_analyzer::entity::native::EntityEventCount<#marker> for #name {
            fn num_events(&self) -> usize {
                self.#field.num_events()
            }
        }
    });
    let docs = format!("Stores every entity type in `{model}`.");
    Ok(NativeModelStoreCode {
        store_type_def: quote! {
            #[doc = #docs]
            pub struct #name {
                #(#fields: ::quent_analyzer::entity::native::NativeStore<#markers>,)*
            }
        },
        store_impl: quote! {
            impl #name {
                #from_events

                /// Loads every entity type from the loader.
                ///
                /// # Errors
                ///
                /// Returns an error if loading or event indexing fails.
                pub fn try_from_loader<L>(_loader: &L) -> ::quent_analyzer::Result<Self>
                where
                    L: ?Sized,
                    #(L: ::quent_analyzer::event::EventLoader<#markers, Error = ::quent_analyzer::Error>,)*
                {
                    #(let #fields = ::quent_analyzer::entity::native::NativeStore::<#markers>::try_from_loader(_loader)?;)*
                    Ok(Self { #(#fields,)* })
                }

                #build_ref_tree_index

                /// Returns the span from the earliest to the latest event across
                /// all entity types, or `None` if the store is empty.
                pub fn time_span(&self) -> ::core::option::Option<::quent_analyzer::SpanUnixNanoSec> {
                    let spans: &[::core::option::Option<::quent_analyzer::SpanUnixNanoSec>] = &[
                        #(self.#fields.time_span(),)*
                    ];
                    spans.iter().copied().flatten().reduce(|a, b| a.extend(&b))
                }

                /// Lists the IDs of one entity type.
                pub fn entity_ids<E: ::quent_analyzer::events::EntityMarker>(&self) -> ::quent_analyzer::Result<impl Iterator<Item = ::quent_analyzer::entity::Id<E>>>
                where
                    Self: ::quent_analyzer::entity::EntityStore<E, Error = ::quent_analyzer::Error>,
                {
                    <Self as ::quent_analyzer::entity::EntityStore<E>>::entity_ids(self)
                }

                /// Iterates over borrowed handles of one entity type in unspecified order.
                pub fn entities<E: ::quent_analyzer::events::EntityMarker>(&self) -> ::quent_analyzer::Result<impl Iterator<Item = <Self as ::quent_analyzer::entity::EntityStore<E>>::Handle<'_>>>
                where
                    Self: ::quent_analyzer::entity::EntityStore<E, Error = ::quent_analyzer::Error>,
                {
                    <Self as ::quent_analyzer::entity::EntityStore<E>>::entities(self)
                }

                /// Returns a borrowed typed handle, or `None` if the entity is absent.
                pub fn entity<E: ::quent_analyzer::events::EntityMarker>(&self, id: impl Into<::quent_analyzer::entity::Id<E>>) -> ::quent_analyzer::Result<Option<<Self as ::quent_analyzer::entity::EntityStore<E>>::Handle<'_>>>
                where
                    Self: ::quent_analyzer::entity::EntityStore<E, Error = ::quent_analyzer::Error>,
                {
                    <Self as ::quent_analyzer::entity::EntityStore<E>>::entity(self, id)
                }

                /// Returns the total number of events stored across all instances of `E`.
                pub fn num_events<E: ::quent_analyzer::events::EntityMarker>(&self) -> usize
                where
                    Self: ::quent_analyzer::entity::native::EntityEventCount<E>,
                {
                    <Self as ::quent_analyzer::entity::native::EntityEventCount<E>>::num_events(self)
                }
            }
        },
        entity_store_impls: quote! {
            #(#implementations)*

            impl<E: ::quent_analyzer::events::EntityMarker> ::quent_analyzer::entity::OwnedEventSequenceStore<E> for #name
            where
                Self: ::quent_analyzer::entity::BorrowedEventSequenceStore<E, Error = ::quent_analyzer::Error>,
                E::Payload: Clone,
            {
                fn event_sequence_owned(&self, id: ::quent_analyzer::entity::Id<E>) -> ::quent_analyzer::Result<::quent_analyzer::entity::sequence::EventSequence<E>> {
                    ::quent_analyzer::entity::BorrowedEventSequenceStore::event_sequence(self, id).cloned()
                }
            }
        },
    })
}

fn generate_from_events(
    schema: &Schema,
    markers: &[TokenStream],
    fields: &[syn::Ident],
) -> TokenStream {
    let name = combined_event_ident(schema.name());
    let builders = (0..fields.len())
        .map(|index| quote::format_ident!("builder_{index}"))
        .collect::<Vec<_>>();
    let route_events = if fields.is_empty() {
        quote! {
            let _ = events.into_iter().next();
        }
    } else {
        let patterns = schema
            .entities()
            .map(|entity| combined_event_pattern(entity.path(), &name));
        quote! {
            for event in events {
                match event.data {
                    #(#patterns => #builders.try_push(::quent_analyzer::events::Event::new(event.id, event.timestamp, payload))?,)*
                }
            }
        }
    };
    quote! {
        /// Builds entity stores from combined model events.
        ///
        /// Events for each entity are ordered by timestamp and payload key.
        /// Events with equal keys keep their input order.
        ///
        /// # Errors
        ///
        /// Stops at the first event with a nil entity ID. If all IDs are valid,
        /// returns an error if indexing fails, including duplicate once-events.
        pub fn try_from_events(events: impl ::core::iter::IntoIterator<Item = ::quent_analyzer::events::Event<#name>>) -> ::quent_analyzer::Result<Self> {
            #(let mut #builders = ::quent_analyzer::entity::native::NativeStoreBuilder::<#markers>::default();)*
            #route_events
            Ok(Self { #(#fields: #builders.try_build()?,)* })
        }
    }
}

fn combined_event_pattern(path: &quent_schema::Path, model_event: &syn::Ident) -> TokenStream {
    let namespace = path.namespace();
    let mut variant = type_ident(path.name());
    let mut pattern = quote! { payload };
    for (depth, segment) in namespace.iter().enumerate().rev() {
        let modules = namespace[..=depth].iter().map(module_ident);
        let namespace_variant = type_ident(segment);
        let event = combined_event_ident(segment);
        pattern = quote! { #(#modules::)* #event::#variant(#pattern) };
        variant = namespace_variant;
    }
    quote! { #model_event::#variant(#pattern) }
}

fn combined_event_ident(name: &quent_schema::Identifier) -> syn::Ident {
    quote::format_ident!("{}Event", path_name_pascal(&name.clone().into()))
}

/// Assembles a native model store from its declarations and implementations.
pub(super) fn generate_model(code: &NativeModelStoreCode) -> TokenStream {
    let NativeModelStoreCode {
        store_type_def,
        store_impl,
        entity_store_impls,
    } = code;
    quote! {
        #store_type_def
        #store_impl
        #entity_store_impls
    }
}
