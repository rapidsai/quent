// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Analyzes a filesystem trace from the connection server example.

use std::{env, path::Path};

use quent_analyzer::{
    context::ContextSet,
    entity::EntityHandle,
    event::{EventLoader, filesystem},
    fsm::{FsmHandle, Sequence, TransitionHandle},
    resource::{ResourceClaim, ResourceClaims, ResourceHandle},
};

use crate::demo::{
    Connection, Demo, DemoEntityId, DemoStore, MemoryPool, Query, Server, Thread,
    connection::ConnectionEvents, query::QueryTransitionHandle, server::ServerEvents, walk_tree,
};

#[allow(unused_imports, dead_code)]
mod demo {
    include!(concat!(env!("OUT_DIR"), "/demo.rs"));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {
            let output = tempfile::tempdir()?;
            let context_id = quent_simple_instrumentation::run_with_ndjson(output.path())?;
            analyze(filesystem::Loader::try_new(
                output.path(),
                ContextSet::one(context_id),
            )?)
        }
        [directory, id] => {
            let context_id = id.to_str().ok_or("Expected a context UUID")?.parse()?;
            analyze(filesystem::Loader::try_new(
                Path::new(directory),
                ContextSet::one(context_id),
            )?)
        }
        _ => Err("Usage: quent-simple-analysis [EVENTS_DIRECTORY CONTEXT_UUID]".into()),
    }
}

fn analyze(loader: filesystem::Loader<Demo>) -> Result<(), Box<dyn std::error::Error>> {
    // Load all entity types into the generated schema-wide store.
    let store = DemoStore::try_from_loader(&loader)?;
    if store.num_events::<Server>() == 0 {
        return Err("No Server events found.".into());
    }

    // A loader loads raw events through the [`EventLoader`] trait. This is a
    // trait such that loading can be backed by various implementations without
    // having to change this code. The events here are not necessarily grouped
    // by entity or guaranteed to be ordered by timestamp.
    for event in EventLoader::<Query>::events(&loader)?.take(2) {
        println!("{event:?}");
    }
    println!("  ...");

    // Take the first Connection handle. It borrows the stored entity and
    // gives us access to its events through schema-defined accessors.
    if let Some(entity) = store.entities::<Connection>()?.next() {
        // We can access its underlying event sequence. This is now scoped to
        // this particular entity only and it is ordered by timestamp.
        for event in entity.event_sequence().events() {
            println!("{event:?}");
        }
        println!("  ...");

        // Access some properties common to all entities.
        println!(
            "\nObserved entity {} between {} and {}",
            entity.id().uuid(),
            entity.earliest_timestamp(),
            entity.latest_timestamp()
        );

        // Access some entity-specific properties:
        if let Some(opened) = entity.opened() {
            println!(
                "\tOpened at {} to {}:{}",
                opened.timestamp(),
                opened.peer().host,
                opened.peer().port
            );
            // The `opened` event carries a typed reference to the parent
            // Server. The lookup returns `None` if the store has no events
            // for that Server.
            if let Some(server) = store.entity(opened.host())? {
                println!(
                    "\tOwned by server booted at {}",
                    server.booted().timestamp()
                );
            }
        }

        // The "transfer" event on the "Connection" entity can occur multiple
        // times per entity as described in the schema.
        for transfer in entity.transfer() {
            println!(
                "\tTransfer: @={} size={}",
                transfer.timestamp(),
                transfer.bytes()
            )
        }
    }

    // Iterate over instances of an FSM entity type:
    for query in store.entities::<Query>()? {
        println!(
            "\nQuery {}: {} states",
            query.id().uuid(),
            query.num_states()
        );

        // Each FSM state spans two consecutive transitions.
        for state in query.states() {
            let span = state.span();
            let opening = state.opening_transition();
            let closing = state.closing_transition();
            println!(
                "\t{:>10}: seq={:>2} next={:>8} final={:<5} [{}..{})",
                state.name(),
                opening.sequence(),
                closing.name(),
                closing.is_final(), // The final transition closes the last state.
                span.start(),
                span.end(),
            );

            // We can inspect type-safe state attributes
            if let QueryTransitionHandle::Running(running) = opening {
                println!("\t\trows processed: {}", running.rows());
            }

            // A claim on the opening transition applies for the whole state.
            // A unit resource such as a thread contributes one implicit unit.
            for claim in ResourceClaims::<Thread>::claims(opening) {
                let id = claim.resource_id();
                for value in claim.values() {
                    println!(
                        "\t\tclaimed {} {} from thread {}",
                        value.value,
                        value.capacity,
                        id.uuid()
                    );
                }
                if let Some(thread) = store.entity(id)? {
                    let _capacities = thread.capacities();
                }
            }

            // The claim names a pool and carries the number of bytes the query uses.
            // The pool records its available capacity on a separate event.
            for claim in ResourceClaims::<MemoryPool>::claims(opening) {
                let id = claim.resource_id();
                for value in claim.values() {
                    println!(
                        "\t\tclaimed {} {} from memory pool {}",
                        value.value,
                        value.capacity,
                        id.uuid()
                    );
                }
                if let Some(pool) = store.entity(id)? {
                    let _recorded_bound = pool.bound_updates().next();
                }
            }
        }
    }

    // Start the tree walk from a typed Server ID.
    if let Some(root) = store.entity_ids::<Server>()?.next() {
        let index = store.build_ref_tree_index()?;
        println!("\nEntity tree:");
        walk_tree(&index, DemoEntityId::Server(root), |id, depth| {
            let indent = "  ".repeat(depth);
            let marker = if depth == 0 { '◆' } else { '↳' };
            println!("{indent}{marker} {} [{}]", id.type_name(), id.uuid());
            true
        })?;
    }
    Ok(())
}
