// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

#[allow(unused)]
mod instrumentation {
    include!(concat!(env!("OUT_DIR"), "/queue_metrics.rs"));
}

use instrumentation::{Context, DynamicAttributes, Noop, QueueDepth, QueueMetrics, Worker};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let context = Context::<QueueMetrics>::try_new(Noop)?;

    let mut worker = context.observer::<Worker>().handle();
    worker.started()?;

    let mut queue_depth = context.observer::<QueueDepth>().handle();
    queue_depth.initialized(worker.as_entity_ref())?;

    queue_depth.enqueued(1, 3)?;
    queue_depth.enqueued(2, 1)?;

    let mut details = DynamicAttributes::new();
    details.add("consumer", "worker-1");
    queue_depth.dequeued(1, details)?;

    Ok(())
}
