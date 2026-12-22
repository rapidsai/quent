// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "channel-per-thread")]

#[allow(unused)]
mod demo {
    include!(concat!(env!("OUT_DIR"), "/demo.rs"));
}

#[cfg(feature = "channel-per-thread-indexed")]
use demo::{Connection, Demo, DemoEvent, Noop, Server};

use quent_instrumentation::{Context, EventCallback, RuntimeOptions};
use std::num::NonZeroUsize;
#[cfg(feature = "channel-per-thread-indexed")]
use std::sync::mpsc;

#[cfg(feature = "channel-per-thread-indexed")]
#[test]
fn live_handles_reserve_slots_and_reuse_keeps_streams_isolated() {
    let (tx, rx) = mpsc::channel();
    let open = |id| {
        let tx = tx.clone();
        let mut options = RuntimeOptions::default();
        options.worker_threads = NonZeroUsize::new(1);
        Context::<Demo>::try_new_with_options(
            EventCallback::<DemoEvent>::new(move |event| tx.send((id, event.timestamp)).unwrap()),
            options,
        )
        .map(|context| {
            context.observer::<Server>().handle().booted_at(id).unwrap();
            context.observer::<Connection>().handle()
        })
    };
    let mut connections: Vec<_> = (0..16).map(|id| open(id).unwrap()).collect();
    let _noop = Context::<Demo>::try_new(Noop).unwrap();
    let error = open(16).err().expect("all 16 connection slots are held");
    assert!(error.to_string().contains("Connection"));
    assert!(error.to_string().contains("channel_slots = 16"));

    for (id, connection) in connections.iter().enumerate() {
        connection.transfer_at(100 + id as u64, 10, None).unwrap();
    }
    drop(connections.pop());
    open(16).unwrap().transfer_at(116, 10, None).unwrap();
    drop(connections);
    drop(tx);
    let mut actual: Vec<_> = rx.into_iter().collect();
    actual.sort_unstable();
    let expected: Vec<_> = (0..17).flat_map(|id| [(id, id), (id, 100 + id)]).collect();
    assert_eq!(actual, expected);
}

#[allow(unused)]
mod single {
    include!(concat!(env!("OUT_DIR"), "/serde_false_combined_true.rs"));
}

#[test]
fn default_slot_follows_the_last_owner() {
    let open = || {
        let mut options = RuntimeOptions::default();
        options.worker_threads = NonZeroUsize::new(1);
        Context::<single::Demo>::try_new_with_options(
            EventCallback::<single::DemoEvent>::new(|_| {}),
            options,
        )
    };
    // Hold a later entity so the failed context must release earlier slots.
    let handle = open().unwrap().observer::<single::Server>().handle();
    #[cfg(feature = "channel-per-thread-indexed")]
    assert!(open().is_err());
    #[cfg(not(feature = "channel-per-thread-indexed"))]
    drop(open().unwrap());
    drop(handle);
    drop(open().unwrap());
}
