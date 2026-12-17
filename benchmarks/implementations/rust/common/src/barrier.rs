// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::sync::{
    Barrier,
    atomic::{AtomicUsize, Ordering},
};

pub(super) enum BatchBarrier {
    Blocking(Barrier),
    Spin {
        threads: usize,
        arrived: AtomicUsize,
        generation: AtomicUsize,
    },
}

impl BatchBarrier {
    pub(super) fn new(threads: usize, available: usize) -> Self {
        // Waking a parked producer can take longer than a whole batch. Only
        // spin when every producer can run on a separate logical CPU.
        if threads > available {
            return Self::Blocking(Barrier::new(threads));
        }
        Self::Spin {
            threads,
            arrived: AtomicUsize::new(0),
            generation: AtomicUsize::new(0),
        }
    }

    pub(super) fn wait(&self) {
        match self {
            Self::Blocking(barrier) => {
                barrier.wait();
            }
            Self::Spin {
                threads,
                arrived,
                generation,
            } => {
                let current = generation.load(Ordering::Acquire);
                // The last arrival acquires the other producers' writes and
                // publishes them with the reset before anyone can re-enter.
                if arrived.fetch_add(1, Ordering::AcqRel) == threads - 1 {
                    arrived.store(0, Ordering::Relaxed);
                    generation.store(current.wrapping_add(1), Ordering::Release);
                } else {
                    while generation.load(Ordering::Acquire) == current {
                        std::hint::spin_loop();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_when_parallelism_is_insufficient_or_unknown() {
        assert!(matches!(BatchBarrier::new(2, 2), BatchBarrier::Spin { .. }));
        for available in [0, 1] {
            assert!(matches!(
                BatchBarrier::new(2, available),
                BatchBarrier::Blocking(_)
            ));
        }
    }

    #[test]
    fn successive_batches_publish_every_producers_writes() {
        let barrier = BatchBarrier::new(2, 2);
        let progress = [AtomicUsize::new(0), AtomicUsize::new(0)];
        std::thread::scope(|scope| {
            for id in 0..2 {
                let barrier = &barrier;
                let progress = &progress;
                scope.spawn(move || {
                    let mut synchronized = true;
                    for batch in 1..=1_000 {
                        progress[id].store(batch, Ordering::Relaxed);
                        barrier.wait();
                        synchronized &= progress[1 - id].load(Ordering::Relaxed) == batch;
                        barrier.wait();
                    }
                    assert!(synchronized);
                });
            }
        });
    }
}
