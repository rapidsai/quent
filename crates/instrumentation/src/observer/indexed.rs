// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Typed thread-local producers for indexed observers.

use crate::Event;
pub use quent_channel::mpsc::indexed::{ProducerCell, SlotPool};
use quent_channel::mpsc::{self, indexed::Slot};
use std::thread::LocalKey;

type Key<T> = &'static LocalKey<ProducerCell<Event<T>>>;

pub struct Index<T: 'static> {
    key: Key<T>,
    _slot: Slot,
}

impl<T: quent_events::EventPayload> Index<T> {
    pub fn reserve<const N: usize>(
        pool: &'static SlotPool<N>,
        keys: &[Key<T>; N],
    ) -> Result<Self, String> {
        let slot = pool.reserve().ok_or_else(|| {
            format!(
                "No free channel slots for entity '{}' (channel_slots = {N}). \
                 Drop an existing context and its remaining observers and handles, \
                 or configure more slots (up to 64).",
                T::NAME
            )
        })?;
        Ok(Self {
            key: keys[slot.index()],
            _slot: slot,
        })
    }
}

pub(super) struct Sender<T: 'static> {
    pub(super) tx: mpsc::Sender<Event<T>>,
    pub(super) index: Index<T>,
}

impl<T: Send + 'static> Sender<T> {
    #[inline]
    pub(super) fn send(&self, event: Event<T>) -> Result<(), Event<T>> {
        self.tx.send_indexed(self.index.key, event)
    }
}

// Select the expansion here so downstream crates need no matching Cargo feature.
#[doc(hidden)]
#[macro_export]
macro_rules! entity_observer {
    ($event:ty, $context:expr, $provider:expr) => {
        $crate::entity_observer!($event, $context, $provider, PRODUCER)
    };
    ($event:ty, $context:expr, $provider:expr, $($key:ident),+) => {{
        const SLOTS: usize = [$(stringify!($key)),+].len();
        static POOL: $crate::indexed::SlotPool<SLOTS> = $crate::indexed::SlotPool::new();
        // Select the TLS key at observer creation so sends need no slot lookup.
        ::std::thread_local! {
            $(static $key: $crate::indexed::ProducerCell<$crate::Event<$event>> =
                const { $crate::indexed::ProducerCell::new() };)+
        }
        ($context).observer::<$event>($provider, || $crate::indexed::Index::reserve(&POOL, &[$(&$key),+]))
    }};
}
