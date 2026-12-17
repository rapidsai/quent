// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES.
// SPDX-License-Identifier: Apache-2.0

//! Indexed producer lookup for generated entity observers.

use crate::{Event, ObserverInner};
use quent_channel::mpsc::indexed::Slot;
pub use quent_channel::mpsc::indexed::{ProducerCell, SlotPool};
use std::thread::LocalKey;

type Key<T> = &'static LocalKey<ProducerCell<Event<T>>>;

pub(super) struct Index<T: 'static> {
    pub(super) key: Key<T>,
    _slot: Slot,
}

impl<T> ObserverInner<T> {
    /// Reserves a producer slot for an active observer until its final owner drops.
    ///
    /// # Panics
    ///
    /// Panics when all configured slots for this entity type are occupied.
    pub fn indexed<const N: usize>(
        mut self,
        pool: &'static SlotPool<N>,
        keys: &'static [Key<T>; N],
    ) -> Self {
        if self.tx.is_some() {
            let slot = pool
                .reserve()
                .unwrap_or_else(|| panic!("at most {N} live channels per entity type"));
            self.index = Some(Index {
                key: keys[slot.index()],
                _slot: slot,
            });
        }
        self
    }
}

// Select the expansion in the runtime crate so generated crates need no matching Cargo feature.
#[doc(hidden)]
#[macro_export]
macro_rules! entity_observer {
    ($event:ty, $observer:expr, $slots:literal, $($key:ident),+) => {{
        static POOL: $crate::indexed::SlotPool<$slots> = $crate::indexed::SlotPool::new();
        // Select the TLS key at observer creation so sends need no slot lookup.
        ::std::thread_local! {
            $(static $key: $crate::indexed::ProducerCell<$crate::Event<$event>> =
                const { $crate::indexed::ProducerCell::new() };)+
        }
        ($observer).indexed(&POOL, &[$(&$key),+])
    }};
}
