// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generation of schema-ordered typed tree traversal.

use proc_macro2::TokenStream;
use quent_schema::Schema;
use quote::quote;

use crate::entities::{id::ModelEntityIds, ref_tree};

/// Generates a Reference Tree walker that yields model entity IDs.
pub(super) fn generate(schema: &Schema, ids: &ModelEntityIds<'_>) -> TokenStream {
    if !ref_tree::uses_constraint(schema) {
        return TokenStream::new();
    }

    let entity_id = &ids.name;
    let entities = ids
        .variants
        .iter()
        .zip(super::entity_names(schema))
        .map(|(variant, name)| {
            let entity = variant.entity;
            let walk = quote::format_ident!("walk_{}", name.to_string().trim_start_matches("r#"));
            (entity, variant, walk, ref_tree::parent_type(schema, entity))
        })
        .collect::<Vec<_>>();

    let roots = entities.iter().map(|(_, variant, walk, _)| {
        let variant = &variant.name;
        quote! { #entity_id::#variant(id) => #walk(index.ref_tree(id)?, 0, &mut visit) }
    });
    let walkers = entities.iter().map(|(entity, variant, walk, _)| {
        let marker = &variant.marker;
        let variant = &variant.name;
        let children = entities
            .iter()
            .filter(|(_, _, _, parent)| parent.as_ref() == Some(entity.path()))
            .map(|(_, child, walk_child, _)| {
                let child_marker = &child.marker;
                quote! {
                    for child in node.children::<#child_marker>() {
                        #walk_child(child, depth + 1, visit);
                    }
                }
            })
            .collect::<Vec<_>>();
        let visit_node = quote! { visit(#entity_id::#variant(node.entity_id()), depth) };
        let body = if children.is_empty() {
            quote! { #visit_node; }
        } else {
            quote! {
                if #visit_node {
                    #(#children)*
                }
            }
        };
        quote! {
            fn #walk(
                node: ::quent_analyzer::ref_tree::RefTreeNode<'_, #marker>,
                depth: usize,
                visit: &mut impl FnMut(#entity_id, usize) -> bool,
            ) {
                #body
            }
        }
    });

    quote! {
        /// Walks a subtree in parent-first order.
        ///
        /// `visit` takes the entity ID and its depth as separate arguments.
        /// The selected root has depth zero. Return `true` to visit the
        /// entity's children or `false` to skip them.
        ///
        /// For each parent, child types are visited in schema declaration
        /// order. Siblings of the same type follow the order supplied when the
        /// index was built. For a store-built index, the backend supplies this
        /// order and may supply a different order each time the index is
        /// constructed. Repeated walks of the same index use the same sibling
        /// order.
        ///
        /// # Errors
        ///
        /// Returns an error if the root is absent or has the wrong type.
        pub fn walk_tree(
            index: &::quent_analyzer::ref_tree::RefTreeIndex,
            root: #entity_id,
            mut visit: impl FnMut(#entity_id, usize) -> bool,
        ) -> ::quent_analyzer::Result<()> {
            #(#walkers)*

            match root { #(#roots),* }
            Ok(())
        }
    }
}
