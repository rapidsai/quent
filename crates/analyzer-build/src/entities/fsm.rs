// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generation of borrowing FSM transition handles.

use proc_macro2::TokenStream;
use quent_events_build::{Options, common::type_ident};
use quent_schema::Entity;
use quote::quote;

use super::{handles, store};

pub(super) struct FsmCode {
    pub(super) declarations: TokenStream,
    pub(super) store: store::FsmStoreCode,
}

pub(super) fn ident(entity: &Entity) -> syn::Ident {
    let entity = type_ident(entity.path().name());
    quote::format_ident!(
        "{}TransitionHandle",
        entity.to_string().trim_start_matches("r#")
    )
}

pub(super) fn generate(
    entity: &Entity,
    fsm: &quent_fsm::Fsm,
    opts: &Options,
    marker: &TokenStream,
    original: &TokenStream,
) -> FsmCode {
    let transition = ident(entity);
    let mut variants = Vec::new();
    let mut timestamp_arms = Vec::new();
    let mut name_arms = Vec::new();
    let mut sequence_arms = Vec::new();
    let mut initial_arms = Vec::new();
    let mut final_arms = Vec::new();
    let mut event_impls = Vec::new();
    let ordered = quote! {
        (::quent_analyzer::Timestamp::timestamp(self), ::quent_analyzer::fsm::Sequence::sequence(self))
            < (::quent_analyzer::Timestamp::timestamp(next), ::quent_analyzer::fsm::Sequence::sequence(next))
    };
    let valid_pairs = fsm.transitions().iter().map(|edge| {
        let source = type_ident(edge.source());
        let target = type_ident(edge.target());
        quote! { (Self::#source(_), Self::#target(_)) }
    });
    for event in entity.events() {
        let variant = type_ident(event.name());
        let handle = handles::ident(event);
        let name = event.name().to_string();
        let is_initial = event.name() == fsm.initial_state();
        let is_final = fsm.is_final_state(event.name());
        let allows_self = fsm
            .transitions()
            .iter()
            .any(|edge| edge.source() == event.name() && edge.target() == event.name());
        let valid_self = if allows_self {
            ordered.clone()
        } else {
            quote! { false }
        };
        let next_arg = if allows_self {
            quote! { next }
        } else {
            quote! { _next }
        };
        variants.push(quote! { #variant(#handle<'a>) });
        timestamp_arms.push(
            quote! { Self::#variant(handle) => ::quent_analyzer::Timestamp::timestamp(handle) },
        );
        name_arms.push(
            quote! { Self::#variant(handle) => ::quent_analyzer::fsm::TransitionHandle::name(handle) },
        );
        sequence_arms.push(
            quote! { Self::#variant(handle) => ::quent_analyzer::fsm::Sequence::sequence(handle) },
        );
        final_arms.push(
            quote! { Self::#variant(handle) => ::quent_analyzer::fsm::TransitionHandle::is_final(handle) },
        );
        initial_arms.push(
            quote! { Self::#variant(handle) => ::quent_analyzer::fsm::TransitionHandle::is_initial(handle) },
        );
        event_impls.push(quote! {
            impl ::quent_analyzer::Timestamp for #handle<'_> {
                fn timestamp(&self) -> ::quent_analyzer::TimeUnixNanoSec {
                    self.event.timestamp
                }
            }
            impl ::quent_analyzer::fsm::Sequence for #handle<'_> {
                fn sequence(&self) -> u16 {
                    ::quent_analyzer::fsm::Sequence::sequence(&self.event.data)
                }
            }
            impl ::quent_analyzer::fsm::TransitionHandle for #handle<'_> {
                fn name(&self) -> &'static str { #name }
                fn is_initial(&self) -> bool { #is_initial }
                fn is_final(&self) -> bool { #is_final }
                fn is_valid_next(&self, #next_arg: &Self) -> bool { #valid_self }
            }
        });
    }
    let debug = opts.debug.then(|| quote! { #[derive(Debug)] });
    let docs = format!("Borrows a transition event of `{}`.", entity.path());
    FsmCode {
        declarations: quote! {
            #(#event_impls)*

            #[doc = #docs]
            #[derive(Clone, Copy)]
            #debug
            pub enum #transition<'a> {
                #(#variants,)*
            }
            impl ::quent_analyzer::Timestamp for #transition<'_> {
                fn timestamp(&self) -> ::quent_analyzer::TimeUnixNanoSec {
                    match self { #(#timestamp_arms,)* }
                }
            }
            impl ::quent_analyzer::fsm::Sequence for #transition<'_> {
                fn sequence(&self) -> u16 {
                    match self { #(#sequence_arms,)* }
                }
            }
            impl ::quent_analyzer::fsm::TransitionHandle for #transition<'_> {
                fn name(&self) -> &'static str {
                    match self { #(#name_arms,)* }
                }
                fn is_final(&self) -> bool {
                    match self { #(#final_arms,)* }
                }
                fn is_initial(&self) -> bool {
                    match self { #(#initial_arms,)* }
                }
                fn is_valid_next(&self, next: &Self) -> bool {
                    matches!((self, next), #(#valid_pairs)|*) && #ordered
                }
            }
        },
        store: store::generate_fsm(entity, marker, original, &transition),
    }
}
