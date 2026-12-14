// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generation of entity-specific event access.

use std::collections::BTreeMap;

use proc_macro2::TokenStream;
use quent_events_build::{
    Options,
    common::{module_ident, relative_type_path, type_ident},
};
use quent_schema::{Entity, Event, Identifier, Schema};
use quote::quote;

use crate::{EntityStoreImplementations, GenerateError, entities::store::EventStoreCode};

mod accessors;
mod fsm;
mod handles;
pub(crate) mod id;
pub(crate) mod namespaces;
pub(crate) mod ordering;
pub(crate) mod ref_tree;
pub(crate) mod resource;
mod store;

#[cfg(test)]
mod tests;

/// Backend-independent handle and accessor declarations for one schema event.
struct EventCode {
    /// The borrowing handle type and its field accessors.
    ///
    /// For example, `pub struct InitHandle<'a> { event: &'a Event<TaskEvent>
    /// }`.
    handle_type_def: TokenStream,
    /// An accessor declaration for the entity-specific trait.
    ///
    /// For example, `fn init(&self) -> Option<InitHandle<'_>>;`.
    accessor_method_decl: TokenStream,
    /// Store fragments grouped by backend.
    store: EventStoreCode,
}

/// Generates the model entity ID, event handles, access traits, and indices.
pub(super) fn generate<'a>(
    schema: &'a Schema,
    opts: &Options,
    events: &mut syn::File,
    stores: &EntityStoreImplementations,
    resources: &resource::Resources<'_>,
) -> Result<id::ModelEntityIds<'a>, GenerateError> {
    let mut names = BTreeMap::new();
    let generate_ref_tree = ref_tree::uses_constraint(schema);
    for entity in schema.entities() {
        let items = namespaces::for_entity(events, entity, &mut names)?;
        let generated =
            generate_entity(schema, entity, opts, stores, generate_ref_tree, resources)?;
        namespaces::extend(items, generated, entity)?;
    }
    let ids = id::ModelEntityIds::new(schema, events)?;
    let declaration =
        syn::parse2::<syn::File>(ids.declaration()).map_err(GenerateError::InvalidGeneratedCode)?;
    events.items.extend(declaration.items);
    Ok(ids)
}

/// Generates event handles, an access trait, and indices for one entity.
fn generate_entity(
    schema: &Schema,
    entity: &Entity,
    opts: &Options,
    stores: &EntityStoreImplementations,
    generate_ref_tree: bool,
    resources: &resource::Resources<'_>,
) -> Result<syn::File, GenerateError> {
    let mut namespace = entity.path().namespace().to_vec();
    let module = module_ident(entity.path().name());
    namespace.push(entity.path().name().clone());
    let parents = vec![quote!(super); namespace.len()];
    let marker = relative_type_path(entity.path(), &[], "");
    let marker = quote! { #(#parents::)* #marker };
    let original = match quent_events_build::extern_type(entity)? {
        Some(path) => quote! { #path },
        None => {
            let original = relative_type_path(entity.path(), &[], "Event");
            quote! { #(#parents::)* #original }
        }
    };
    let entity_name = type_ident(entity.path().name())
        .to_string()
        .trim_start_matches("r#")
        .to_owned();
    let access = quote::format_ident!("{}Events", entity_name);
    let event_index_ident = quote::format_ident!("{}EventIndex", entity_name);
    let fsm = quent_fsm::Fsm::try_from_entity(entity)?;
    let is_resource = resources.is_resource(entity);
    let mut type_names = BTreeMap::new();
    if fsm.is_some() {
        type_names.insert(
            fsm::ident(entity).to_string(),
            "FSM transition handle".to_owned(),
        );
    }
    let mut method_names = BTreeMap::from([
        ("id".to_owned(), "entity identity".to_owned()),
        (
            "earliest_timestamp".to_owned(),
            "entity earliest timestamp".to_owned(),
        ),
        (
            "latest_timestamp".to_owned(),
            "entity latest timestamp".to_owned(),
        ),
        ("time_span".to_owned(), "entity time span".to_owned()),
        ("num_events".to_owned(), "entity event count".to_owned()),
        ("type_name".to_owned(), "entity type name".to_owned()),
        (
            "event_sequence".to_owned(),
            "raw event sequence accessor".to_owned(),
        ),
        (
            "event_index".to_owned(),
            "native event index accessor".to_owned(),
        ),
    ]);
    if fsm.is_some() {
        for name in [
            "num_states",
            "is_valid",
            "is_empty",
            "transition",
            "transitions",
            "state",
            "states",
            "first",
            "last",
        ] {
            method_names.insert(name.to_owned(), "FSM accessor".to_owned());
        }
    }
    if generate_ref_tree {
        method_names.insert("parent_id".to_owned(), "Reference Tree parent".to_owned());
    }
    let mut code = Vec::new();
    for event in entity.events() {
        let handle = handles::ident(event);
        let method = accessors::ident(event, is_resource);
        let origin = format!("event {}::{}", entity.path(), event.name());
        for (names, name) in [
            (&mut type_names, handle.to_string()),
            (&mut method_names, method.to_string()),
        ] {
            if let Some(first) = names.insert(name.clone(), origin.clone()) {
                return Err(GenerateError::EntityEventsNameConflict {
                    name,
                    first,
                    second: origin.clone(),
                });
            }
        }
        code.push(generate_event(
            schema, entity, event, &namespace, opts, &original, &method,
        )?);
    }
    let handles = code.iter().map(|event| &event.handle_type_def);
    let methods = code.iter().map(|event| &event.accessor_method_decl);
    let fsm = fsm
        .as_ref()
        .map(|fsm| fsm::generate(entity, fsm, opts, &marker, &original));
    let fsm_declarations = fsm.as_ref().map(|fsm| &fsm.declarations);
    let resource_declarations = resources.generate(entity, &namespace, &marker, &original)?;
    let native_store = stores.native.then(|| {
        store::generate_entity(
            entity,
            &event_index_ident,
            &access,
            &marker,
            &code,
            fsm.as_ref(),
        )
    });
    let ref_tree =
        generate_ref_tree.then(|| ref_tree::generate(schema, entity, &marker, &original));
    let docs = format!("Provides event-type-scoped access for `{}`.", entity.path());
    syn::parse2(quote! {
        pub mod #module {
            #(#handles)*
            #fsm_declarations
            #resource_declarations
            #[doc = #docs]
            pub trait #access: ::quent_analyzer::entity::EntityHandle<Entity = #marker> {
                #(#methods)*
            }
            #native_store
            #ref_tree
        }
    })
    .map_err(GenerateError::InvalidGeneratedCode)
}

/// Generates a borrowing handle, an accessor declaration, and store code for
/// one event.
fn generate_event(
    schema: &Schema,
    entity: &Entity,
    event: &Event,
    namespace: &[Identifier],
    opts: &Options,
    original: &TokenStream,
    method: &syn::Ident,
) -> Result<EventCode, GenerateError> {
    let handle = handles::ident(event);
    let handle_type_def = handles::generate(schema, entity, event, namespace, opts, original)?;
    let variant_pattern = handles::variant_pattern(event, original);
    let handle = quote! { #handle };
    let accessor = accessors::generate(entity, event, &handle, method);
    let store = store::generate_event(
        entity,
        event,
        &handle,
        method,
        &variant_pattern,
        &accessor.method_signature,
    );
    Ok(EventCode {
        handle_type_def,
        accessor_method_decl: accessor.method_decl,
        store,
    })
}
