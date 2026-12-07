// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Emits a small generated instrumentation model through selectable exporters.

use std::path::PathBuf;

use quent_instrumentation::{
    EventCallback, ExporterOptions, FileSystemExporterOptions, FileSystemFormat,
};

use demo::{
    Connection, Context, Demo, DemoEvent, Handle, MemoryPool, MemoryPoolBounds, MemoryPoolUsage,
    Observer, Query, Server, Thread, ThreadPool, ThreadUsage, Uuid,
};

#[allow(unused)]
mod demo {
    include!(concat!(env!("OUT_DIR"), "/demo.rs"));
}

/// Emits the demo events through a debug-printing callback.
pub fn run_with_debug_print() -> Result<Uuid, Box<dyn std::error::Error>> {
    let context = Context::try_new(EventCallback::<DemoEvent>::new(|event| {
        println!("{event:?}")
    }))?;
    emit_events(context)
}

/// Exports the demo events as NDJSON and returns their context ID.
pub fn run_with_ndjson(
    root_export_path: impl Into<PathBuf>,
) -> Result<Uuid, Box<dyn std::error::Error>> {
    let context = Context::try_new(ExporterOptions::FileSystem(FileSystemExporterOptions::new(
        FileSystemFormat::Ndjson,
        root_export_path.into(),
    )))?;
    emit_events(context)
}

fn emit_events(context: Context<Demo>) -> Result<Uuid, Box<dyn std::error::Error>> {
    // The context builds one exporter pipeline per entity event type and
    // exposes the corresponding typed observers.
    let context_id = context.id();

    // `observer.handle()` creates a fresh entity instance to emit events for.
    let mut server = context.observer::<Server>().handle();
    server.booted()?;

    let mut pool = context.observer::<ThreadPool>().handle();
    pool.created(server.as_entity_ref())?;

    let mut thread = context.observer::<Thread>().handle();
    thread.started(pool.as_entity_ref())?;

    let observer: Observer<Connection> = context.observer::<Connection>();
    // Once-cardinality events take `&mut self` and may fire only once, tracked
    // by the handle, hence it is mut:
    let mut conn: Handle<Connection> = observer.handle();

    // One method per entity event:
    conn.opened(
        demo::Endpoint {
            host: "localhost".to_owned(),
            port: 8080,
        },
        Uuid::nil(),
        // A handle can deal out a reference to the entity it represents:
        server.as_entity_ref(),
    )?;
    conn.transfer(1234, None)?;

    // A `dynamic` schema field maps to `DynamicAttributes`, which are
    // dynamically-typed key-value pairs:
    let mut extra = demo::DynamicAttributes::new();
    extra.add("peer_agent", "curl/8.4");
    extra.add("chunk_index", 3_u64);
    extra.add("compressed", true);
    conn.transfer(
        5678,
        Some(demo::Meta {
            tags: vec!["tls".to_string(), "keepalive".to_string()],
            extra,
        }),
    )?;

    // `as_entity_ref_with` produces an entity ref that also carries data:
    conn.routed(server.as_entity_ref_with(demo::Route { hops: 3 }))?;

    const MIB: u64 = 1024 * 1024;
    let mut memory = context.observer::<MemoryPool>().handle();
    // Record the pool's capacity once. Each running state carries its own claim.
    memory.created(MemoryPoolBounds { bytes: 256 * MIB })?;

    // FSM transitions consume the prior handle and return the target state's
    // handle.
    let query = context
        .observer::<Query>()
        .handle()
        .submitted("select 1".to_owned(), conn.as_entity_ref())
        .running(
            10,
            thread.as_entity_ref_with(ThreadUsage),
            memory.as_entity_ref_with(MemoryPoolUsage { bytes: 64 * MIB }),
        )
        .running(
            20,
            thread.as_entity_ref_with(ThreadUsage),
            memory.as_entity_ref_with(MemoryPoolUsage { bytes: 128 * MIB }),
        )
        .ready(true);
    let _query_id = query.id();

    conn.closed()?;

    // A once-event returns an error if emitted again.
    assert!(conn.closed_emitted());
    assert!(conn.closed().is_err());

    Ok(context_id)
}
