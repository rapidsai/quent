// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Typed producer storage for channels sharing a generated event type.

use super::{Producer, Sender};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::LocalKey;

/// One thread’s producer for a generated entity channel.
pub struct ProducerCell<T> {
    entry: RefCell<Option<Entry<T>>>,
}

struct Entry<T> {
    channel_id: usize,
    producer: Producer<T>,
}

impl<T> ProducerCell<T> {
    pub const fn new() -> Self {
        Self {
            entry: RefCell::new(None),
        }
    }
}

impl<T> Default for ProducerCell<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Reserves up to `N` simultaneous channels per entity type.
pub struct SlotPool<const N: usize>(AtomicU64);

impl<const N: usize> Default for SlotPool<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> SlotPool<N> {
    pub const fn new() -> Self {
        const {
            assert!(N > 0 && N <= 64);
        }
        // Keep unused high bits occupied so a full pool is always u64::MAX.
        Self(AtomicU64::new(!(u64::MAX >> (64 - N))))
    }

    /// Reserves a free slot until its owner is dropped.
    pub fn reserve(&'static self) -> Option<Slot> {
        // Setting the lowest clear bit preserves all other live reservations.
        let previous = self
            .0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |bits| {
                bits.checked_add(1).map(|next| bits | next)
            })
            .ok()?;
        Some(Slot {
            pool: &self.0,
            index: previous.trailing_ones() as usize,
        })
    }
}

/// A reservation shared by every producer thread for one live channel.
pub struct Slot {
    pool: &'static AtomicU64,
    index: usize,
}

impl Slot {
    /// Index reserved for this channel until the slot is dropped.
    pub fn index(&self) -> usize {
        self.index
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.pool.fetch_and(!(1 << self.index), Ordering::Relaxed);
    }
}

impl<T: Send + 'static> Sender<T> {
    /// Sends using a thread-local key reserved for the channel's lifetime.
    #[inline]
    pub fn send_indexed(&self, key: &'static LocalKey<ProducerCell<T>>, value: T) -> Result<(), T> {
        let mut value = Some(value);
        let hit = key.try_with(|local| {
            let mut entry = local.entry.borrow_mut();
            let entry = entry.as_mut()?;
            // Other threads may retain a producer long after its slot was released.
            if entry.channel_id != self.shared.id {
                return None;
            }
            Some(entry.producer.push(value.take().unwrap()))
        });
        match hit {
            Ok(Some(result)) => result,
            Ok(None) => self.install(key, value.unwrap()),
            Err(_) => self.send_fallback(value.unwrap()),
        }
    }

    #[cold]
    fn install(&self, key: &'static LocalKey<ProducerCell<T>>, value: T) -> Result<(), T> {
        let Some(mut producer) = self.register() else {
            return Err(value);
        };
        producer.push(value)?;
        let entry = Entry {
            channel_id: self.shared.id,
            producer,
        };
        // Payload destructors must run outside the cell borrow.
        let retired = key.with(|local| local.entry.borrow_mut().replace(entry));
        drop(retired);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpsc::unbounded_channel;
    use std::num::NonZeroUsize;

    #[test]
    fn reusing_a_slot_preserves_the_previous_channels_backlog() {
        const CAPACITY: usize = 64;
        static POOL: SlotPool<CAPACITY> = SlotPool::new();
        thread_local! { static KEY: ProducerCell<usize> = const { ProducerCell::new() }; }
        let mut slots: Vec<_> = (0..CAPACITY).map(|_| POOL.reserve().unwrap()).collect();
        assert!(POOL.reserve().is_none());
        let (old, mut old_rx) = unbounded_channel();
        let (new, mut new_rx) = unbounded_channel();
        let retired = slots.pop().unwrap();
        std::thread::scope(|scope| {
            let (resume, reuse) = std::sync::mpsc::channel();
            let (ready, wait) = std::sync::mpsc::channel();
            scope.spawn(move || {
                old.send_indexed(&KEY, 1).unwrap();
                ready.send(retired).unwrap();
                let next: Slot = reuse.recv().unwrap();
                assert_eq!(next.index(), CAPACITY - 1);
                new.send_indexed(&KEY, 2).unwrap();
            });
            drop(wait.recv().unwrap());
            resume.send(POOL.reserve().unwrap()).unwrap();
        });
        for (rx, expected) in [(&mut old_rx, 1), (&mut new_rx, 2)] {
            rx.close();
            let mut out = Vec::new();
            while rx.drain_into(&mut out, NonZeroUsize::MAX) != 0 {}
            assert_eq!(out, [expected]);
        }
    }
}
