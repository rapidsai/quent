// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::sync::atomic::{AtomicUsize, Ordering};

use super::BenchResult;

pub(super) struct BatchBarrier {
    threads: usize,
    arrived: AtomicUsize,
    generation: AtomicUsize,
}

impl BatchBarrier {
    pub(super) fn new(threads: usize, available: usize) -> BenchResult<Self> {
        if threads > available {
            return Err(format!(
                "requested {threads} producers, exceeding available parallelism ({available}). \
                 Reduce --threads to at most {available}."
            )
            .into());
        }
        Ok(Self {
            threads,
            arrived: AtomicUsize::new(0),
            generation: AtomicUsize::new(0),
        })
    }

    pub(super) fn wait(&self) {
        let current = self.generation.load(Ordering::Acquire);
        // The last arrival acquires the other producers' writes and
        // publishes them with the reset before anyone can re-enter.
        if self.arrived.fetch_add(1, Ordering::AcqRel) == self.threads - 1 {
            self.arrived.store(0, Ordering::Relaxed);
            self.generation
                .store(current.wrapping_add(1), Ordering::Release);
        } else {
            while self.generation.load(Ordering::Acquire) == current {
                std::hint::spin_loop();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_more_producers_than_available_cpus() {
        assert!(BatchBarrier::new(2, 1).is_err());
        assert!(BatchBarrier::new(2, 2).is_ok());
    }

    #[test]
    fn successive_batches_publish_every_producers_writes() {
        let barrier = BatchBarrier::new(2, 2).unwrap();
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
