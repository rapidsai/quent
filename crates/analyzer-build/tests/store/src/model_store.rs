// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Tests model-wide storage using events exported by the instrumentation example.

use quent_analyzer::{
    Error,
    context::ContextSet,
    entity::{BorrowedEventSequenceStore, EntityHandle, EntityStore, Id, native::NativeStore},
    event::filesystem,
    fsm::{FsmHandle, TransitionHandle},
};

use demo::{Connection, Demo, DemoStore, Query, connection::ConnectionEvents};

#[allow(unused_imports, dead_code)]
mod demo {
    include!(concat!(env!("OUT_DIR"), "/demo.rs"));
}

#[test]
fn loads_example_events_into_the_model_store() {
    let output = tempfile::tempdir().unwrap();
    let context_id = quent_simple_instrumentation::run_with_ndjson(output.path()).unwrap();
    let loader =
        filesystem::Loader::<Demo>::try_new(output.path(), ContextSet::one(context_id)).unwrap();
    let store = DemoStore::try_from_loader(&loader).unwrap();
    assert_eq!(
        [
            store.entities::<Connection>().unwrap().count(),
            store.entities::<demo::Server>().unwrap().count(),
            store.entities::<demo::ThreadPool>().unwrap().count(),
            store.entities::<demo::Thread>().unwrap().count(),
            store.entities::<demo::MemoryPool>().unwrap().count(),
            store.entities::<Query>().unwrap().count(),
        ],
        [1; 6]
    );

    let id = store.entity_ids::<Connection>().unwrap().next().unwrap();
    let connection = store.entity(id).unwrap().unwrap();
    let mut handles = store.entities::<Connection>().unwrap();
    assert!(std::ptr::eq(connection, handles.next().unwrap()));
    assert!(handles.next().is_none());
    assert_eq!(connection.opened().unwrap().peer().host, "localhost");
    assert_eq!(
        connection
            .transfer()
            .map(|event| *event.bytes())
            .collect::<Vec<_>>(),
        [1234, 5678]
    );
    let server_ref = connection.opened().unwrap().host();
    let server = store.entity(server_ref).unwrap().unwrap();
    let span = store.time_span().unwrap();
    assert!(span.contains(&server.time_span()));
    assert!(span.contains(&connection.time_span()));
    assert!(std::ptr::eq(
        server,
        store.entity(server.id()).unwrap().unwrap()
    ));
    assert_eq!(store.event_sequence(id).unwrap().events().len(), 5);
    assert_eq!(store.num_events::<Connection>(), 5);

    let query = store.entities::<Query>().unwrap().next().unwrap();
    assert_eq!(query.first().unwrap().name(), "submitted");
    assert!(query.last().unwrap().closing_transition().is_final());
    assert_eq!(query.num_states(), query.num_events().get() - 1);

    let missing = Id::<Connection>::new(demo::Uuid::nil());
    assert!(store.entity(missing).unwrap().is_none());
    assert!(
        matches!(store.event_sequence(missing), Err(Error::MissingEntity(id)) if id == missing.uuid())
    );

    fn analyze(store: &impl EntityStore<Connection, Error = Error>, id: Id<Connection>) {
        assert!(store.entity_ids().unwrap().eq([id]));
        assert!(store.entities().unwrap().map(|handle| handle.id()).eq([id]));
        assert_eq!(store.entity(id).unwrap().unwrap().num_events().get(), 5);
    }
    let entity_store = NativeStore::<Connection>::try_from_loader(&loader).unwrap();
    assert_eq!(entity_store.num_events(), 5);
    analyze(&entity_store, id);
    analyze(&store, id);
}

#[test]
fn propagates_loader_errors() {
    let output = tempfile::tempdir().unwrap();
    let context_id = quent_simple_instrumentation::run_with_ndjson(output.path()).unwrap();
    let path = output
        .path()
        .join(context_id.to_string())
        .join("Connection/broken.ndjson");
    std::fs::write(&path, "invalid JSON\n").unwrap();
    let loader =
        filesystem::Loader::<Demo>::try_new(output.path(), ContextSet::one(context_id)).unwrap();
    assert!(
        matches!(DemoStore::try_from_loader(&loader), Err(Error::Importer { path: failed, .. }) if failed == path)
    );
}
