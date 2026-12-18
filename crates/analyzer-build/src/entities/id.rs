// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generation of model-wide typed entity IDs.

use std::collections::BTreeSet;

use proc_macro2::TokenStream;
use quent_events_build::common::{raw_ident, relative_type_path, type_ident};
use quent_schema::{Entity, Schema};
use quote::quote;

use crate::GenerateError;

/// Generated ID enum for a schema model.
pub(crate) struct ModelEntityIds<'a> {
    pub(crate) name: syn::Ident,
    /// One variant per schema entity, in declaration order.
    pub(crate) variants: Vec<EntityIdVariant<'a>>,
}

/// Enum variant for one entity's typed ID.
pub(crate) struct EntityIdVariant<'a> {
    pub(crate) entity: &'a Entity,
    /// Variant name unique across schema namespaces.
    pub(crate) name: syn::Ident,
    /// Entity marker path relative to the generated module.
    pub(crate) marker: TokenStream,
}

impl<'a> ModelEntityIds<'a> {
    pub(super) fn new(schema: &'a Schema, events: &syn::File) -> Result<Self, GenerateError> {
        let model = type_ident(schema.name()).to_string();
        let name = quote::format_ident!("{}EntityId", model.trim_start_matches("r#"));
        if events
            .items
            .iter()
            .filter_map(super::namespaces::ident)
            .any(|existing| existing == &name)
        {
            return Err(GenerateError::EntityEventsNameConflict {
                name: name.to_string(),
                first: "existing generated type or namespace".into(),
                second: "model-wide entity ID".into(),
            });
        }

        let mut used_names = BTreeSet::new();
        let variants = schema
            .entities()
            .map(|entity| {
                let path = entity.path();
                let base = path
                    .namespace()
                    .iter()
                    .chain(std::iter::once(path.name()))
                    .map(|part| {
                        type_ident(part)
                            .to_string()
                            .trim_start_matches("r#")
                            .to_owned()
                    })
                    .collect::<String>();
                let mut name = raw_ident(base.clone());
                let mut suffix = 2;
                while !used_names.insert(name.to_string()) {
                    name = raw_ident(format!("{base}{suffix}"));
                    suffix += 1;
                }
                EntityIdVariant {
                    entity,
                    name,
                    marker: relative_type_path(path, &[], ""),
                }
            })
            .collect();

        Ok(Self { name, variants })
    }

    pub(super) fn declaration(&self) -> TokenStream {
        let Self { name, variants } = self;
        let declarations = variants.iter().map(|variant| {
            let EntityIdVariant { name, marker, .. } = variant;
            quote! { #name(::quent_analyzer::entity::Id<#marker>) }
        });
        let names = variants.iter().map(|variant| {
            let name = &variant.name;
            let path = variant.entity.path().to_string();
            quote! { Self::#name(_) => #path }
        });
        let uuids = variants.iter().map(|variant| {
            let name = &variant.name;
            quote! { Self::#name(id) => id.uuid() }
        });

        quote! {
            /// Identifies an entity of any type in this model.
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
            pub enum #name {
                #(#declarations),*
            }

            impl #name {
                /// Returns the entity type's schema path.
                pub fn type_name(self) -> &'static str {
                    match self { #(#names),* }
                }

                /// Returns the entity UUID.
                pub fn uuid(self) -> ::quent_analyzer::events::Uuid {
                    match self { #(#uuids),* }
                }
            }
        }
    }
}
