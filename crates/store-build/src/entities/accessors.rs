// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generation of entity-specific event accessor declarations.

use proc_macro2::TokenStream;
use quent_constraints::Constraint;
use quent_events_build::common::module_ident;
use quent_schema::{Cardinality, Entity, Event};
use quote::quote;

/// The signature and trait declaration of one event accessor.
pub(super) struct AccessorCode {
    /// The signature shared by the trait declaration and backend
    /// implementations.
    ///
    /// For example, `fn init(&self) -> Option<InitHandle<'_>>`.
    pub(super) method_signature: TokenStream,
    /// The documented trait method declaration, including its semicolon.
    ///
    /// For example, `fn init(&self) -> Option<InitHandle<'_>>;`.
    pub(super) method_decl: TokenStream,
}

pub(super) fn ident(event: &Event, is_resource: bool) -> syn::Ident {
    const RESOURCE_ACCESSORS: &[&str] = &["capacities", "bound_updates"];

    let name = module_ident(event.name());
    if is_resource && RESOURCE_ACCESSORS.contains(&name.to_string().as_str()) {
        quote::format_ident!("event_{}", name)
    } else {
        name
    }
}

/// Generates the trait method used to access one event type.
pub(super) fn generate(
    entity: &Entity,
    event: &Event,
    handle: &TokenStream,
    method: &syn::Ident,
) -> AccessorCode {
    let (return_type, docs) =
        if event.cardinality() == Cardinality::Once && entity.events().count() == 1 {
            (
                quote! { #handle<'_> },
                quote! {
                    /// Borrows the entity's sole event.
                },
            )
        } else if event.cardinality() == Cardinality::Once {
            (
                quote! { ::core::option::Option<#handle<'_>> },
                quote! {
                    /// Borrows the recorded event, returning `None` when
                    /// absent.
                },
            )
        } else {
            let docs = if entity
                .annotations()
                .has_constraint(quent_fsm::FsmConstraint::NAME)
            {
                quote! {
                    /// Borrows events in timestamp and sequence number order.
                }
            } else {
                quote! {
                    /// Borrows events in timestamp order; equal timestamps
                    /// retain input order.
                }
            };
            (
                quote! { impl ::core::iter::Iterator<Item = #handle<'_>> },
                docs,
            )
        };
    let method_signature = quote! { fn #method(&self) -> #return_type };
    let method_decl = quote! { #docs #method_signature; };
    AccessorCode {
        method_signature,
        method_decl,
    }
}
