// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::{
    error::Error,
    num::{NonZeroU64, NonZeroUsize},
    thread,
    time::Instant,
};

use crate::{BenchResult, barrier::BatchBarrier};

/// Emits one continuous burst per producer and returns the earliest start time.
///
/// All payloads are prepared before any producer starts emitting. Returns after
/// the producers finish so the caller can drain the exporter before stopping the timer.
///
/// # Errors
///
/// Returns an error if available parallelism is unknown or insufficient for
/// the requested producers, or if emission fails.
pub fn emit_burst<H, P, E>(
    threads: NonZeroUsize,
    events_per_thread: NonZeroU64,
    mut make_handle: impl FnMut() -> H,
    prepare: impl Fn(u64) -> P + Copy + Send,
    emit: impl Fn(&H, P) -> Result<(), E> + Copy + Send,
) -> BenchResult<Instant>
where
    H: Send,
    E: Error + Send + 'static,
{
    let barrier = BatchBarrier::new(threads.get(), thread::available_parallelism()?.get())?;
    thread::scope(|scope| {
        let mut joins = Vec::with_capacity(threads.get());
        for _ in 0..threads.get() {
            let handle = make_handle();
            let barrier = &barrier;
            joins.push(scope.spawn(move || {
                let payloads = (0..events_per_thread.get())
                    .map(prepare)
                    .collect::<Vec<_>>();
                barrier.wait();
                let start = Instant::now();
                for payload in payloads {
                    emit(&handle, payload)?;
                }
                Ok::<_, E>(start)
            }));
        }
        let mut first_start = None;
        for join in joins {
            let start = join.join().map_err(|_| "benchmark thread panicked")??;
            first_start = Some(first_start.map_or(start, |first: Instant| first.min(start)));
        }
        Ok(first_start.unwrap())
    })
}
