// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generation of borrowing event handles.

use std::collections::BTreeMap;

use proc_macro2::TokenStream;
use quent_constraints::Constraint;
use quent_events_build::{
    Options,
    common::{module_ident, type_ident},
    data_type::map_data_type,
};
use quent_schema::{Entity, Event, Identifier, Schema};
use quote::quote;

use crate::GenerateError;

pub(super) fn ident(event: &Event) -> syn::Ident {
    let variant = type_ident(event.name());
    quote::format_ident!("{}Handle", variant.to_string().trim_start_matches("r#"))
}

pub(super) fn field_accessor_ident(field: &Identifier, is_fsm: bool) -> syn::Ident {
    const EVENT_ACCESSORS: &[&str] = &["timestamp"];
    const FSM_ACCESSORS: &[&str] = &[
        "name",
        "sequence",
        "is_initial",
        "is_final",
        "is_valid_next",
    ];

    let field = module_ident(field);
    let name = field.to_string();
    if EVENT_ACCESSORS.contains(&name.as_str())
        || (is_fsm && FSM_ACCESSORS.contains(&name.as_str()))
    {
        quote::format_ident!("field_{}", field)
    } else {
        field
    }
}

/// Generates a borrowing event handle with timestamp and field accessors and
/// checked conversion from a raw event.
pub(super) fn generate(
    schema: &Schema,
    entity: &Entity,
    event: &Event,
    namespace: &[Identifier],
    opts: &Options,
    original: &TokenStream,
) -> Result<TokenStream, GenerateError> {
    let variant = type_ident(event.name());
    let handle = ident(event);
    let variant_pattern = variant_pattern(event, original);
    let is_fsm = entity
        .annotations()
        .has_constraint(quent_fsm::FsmConstraint::NAME);
    let mut names = BTreeMap::from([("timestamp".to_owned(), "event timestamp".to_owned())]);
    let mut methods = Vec::new();
    for field in event.fields() {
        let field_ident = module_ident(field.name());
        let method = field_accessor_ident(field.name(), is_fsm);
        if let Some(first) = names.insert(method.to_string(), field.name().to_string()) {
            return Err(GenerateError::EntityEventsNameConflict {
                name: method.to_string(),
                first,
                second: field.name().to_string(),
            });
        }
        let ty = map_data_type(schema, field.ty(), 0, namespace, &crate::event_runtime())?;
        let docs = format!("Borrows the `{}` field.", field.name());
        let mismatch = (entity.events().count() > 1).then(|| {
            quote! {
                _ => unreachable!("event handle must match its event type"),
            }
        });
        methods.push(quote! {
            #[doc = #docs]
            pub fn #method(&self) -> &'a #ty {
                match &self.event.data {
                    #original::#variant { #field_ident, .. } => #field_ident,
                    #mismatch
                }
            }
        });
    }
    let debug = opts.debug.then(|| quote! { #[derive(Debug)] });
    let docs = format!(
        "Borrows the `{}` event of `{}`.",
        event.name(),
        entity.path()
    );
    let handle_type_def = quote! {
        #[doc = #docs]
        #[derive(Clone, Copy)]
        #debug
        pub struct #handle<'a> {
            event: &'a ::quent_analyzer::Timestamped<#original>,
        }

        impl<'a> #handle<'a> {
            /// Returns the recorded event timestamp.
            pub fn timestamp(&self) -> ::quent_analyzer::TimeUnixNanoSec {
                self.event.timestamp
            }
            #(#methods)*
        }

        /// # Errors
        ///
        /// Returns the borrowed event when its variant does not match.
        impl<'a> ::core::convert::TryFrom<&'a ::quent_analyzer::Timestamped<#original>> for #handle<'a> {
            type Error = &'a ::quent_analyzer::Timestamped<#original>;

            fn try_from(event: &'a ::quent_analyzer::Timestamped<#original>) -> ::core::result::Result<Self, Self::Error> {
                if matches!(&event.data, #variant_pattern) {
                    Ok(Self { event })
                } else {
                    Err(event)
                }
            }
        }
    };
    Ok(handle_type_def)
}

/// Returns a pattern matching one event type without moving its fields.
pub(super) fn variant_pattern(event: &Event, original: &TokenStream) -> TokenStream {
    let variant = type_ident(event.name());
    if event.fields().count() == 0 {
        quote! { #original::#variant }
    } else {
        quote! { #original::#variant { .. } }
    }
}
