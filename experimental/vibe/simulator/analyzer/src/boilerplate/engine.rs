// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema::engine::EngineEvents;

use super::*;

pub type Engine<'a> = &'a NativeEntity<schema::Engine>;

pub(crate) fn engine_custom_attributes(
    configuration: &schema::EngineConfiguration,
) -> Vec<DynamicAttribute> {
    vec![
        DynamicAttribute::u64("workers", configuration.workers),
        DynamicAttribute::u64("threads_per_worker", configuration.threads_per_worker),
        DynamicAttribute::u64("gpus_per_worker", configuration.gpus_per_worker),
        DynamicAttribute::u64("num_workloads", configuration.num_workloads),
        DynamicAttribute::u64("num_queries", configuration.num_queries),
    ]
}

/// Returns the engine details for the UI, including a duration only if an
/// exit event was recorded.
pub(crate) fn engine_to_ui(engine: impl EngineEvents) -> AnalyzerResult<query_engine_ui::Engine> {
    let init = engine.init();
    let start = engine.earliest_timestamp();
    let duration_s = engine
        .exit()
        .is_some()
        .then(|| try_to_secs_relative(engine.latest_timestamp(), start))
        .transpose()?;
    Ok(query_engine_ui::Engine {
        id: engine.id().uuid(),
        start_time_unix_ns: Some(start),
        duration_s,
        instance_name: init.and_then(|event| event.instance_name().clone()),
        custom_attributes: init
            .map(|event| engine_custom_attributes(event.configuration()))
            .unwrap_or_default(),
        implementation: init.map(|event| {
            let implementation = event.implementation();
            query_engine_ui::EngineImplementationAttributes {
                name: implementation.name.clone(),
                version: implementation.version.clone(),
                custom_attributes: implementation.custom_attributes.0.clone(),
            }
        }),
    })
}
