// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Runs instrumentation and loads its filesystem-exported events.

use quent_store::{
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
    // Run the instrumentation example to produce some telemetry we can inspect.
    let output = tempfile::tempdir()?;
    let context_id = quent_instrumentation_build_example::run_with_ndjson(output.path())?;

    // Prepare the filesystem event loader.
    let loader = filesystem::Loader::<Demo>::try_new(output.path(), ContextSet::one(context_id))?;

    // A loader loads raw events through the [`EventLoader`] trait. This is a
    // trait such that loading can be backed by various implementations without
    // having to change this code. The events here are not necessarily grouped
    // by entity or guaranteed to be ordered by timestamp.
    for event in EventLoader::<Query>::events(&loader)?.take(2) {
        println!("{event:?}");
    }
    println!("  ...");

    // Load all entity types into the generated schema-wide store.
    //
    // An entity store can list entities and look up their events by id through
    // the [`EntityStore`] trait.
    //
    // Note that [`EntityStore`] implementations may choose to initialize
    // without using an explicit event iterator such as is provided in this
    // example by the [`EventLoader`] above.
    let store = DemoStore::try_from_loader(&loader)?;

    // Take the ID of the first entity, then look it up and turn it into a
    // handle through which we can access the event data using schema-defined
    // accessors.
    if let Some(id) = store.entities::<Connection>()?.next() {
        let entity = store.entity(id)?.unwrap();
        // Note we unwrap here because we just got the id from the store, so we
        // know it exists there. If this ID is taken from data, it would be
        // prudent to properly handle a missing entity (also see below).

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
            // Since the Connection refers to its parent Server, we can try to
            // look the parent up:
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
    for id in store.entities::<Query>()? {
        let query = store.entity(id)?.unwrap();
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

    // Build the entity relationship index, then select the (first) root
    // instance.
    let index = store.build_ref_tree_index()?;
    if let Some(root) = store.entities::<Server>()?.next() {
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
