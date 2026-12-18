// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Functional test of `UiAnalyzer::data_flow_timeline` over the fixed scenario.
//!
//! Ground truth (times relative to the query epoch at 1s absolute): each task
//! queues + allocates at its slot start, computes from +250ms, and exits at
//! the slot end. `PHYS_SCAN_FILTER_W0` runs TASK_0 and TASK_1 in its 1–2s
//! slot; `PHYS_PARTIAL_AGG_W1` runs TASK_6 and TASK_7 in its 2–3s slot with a
//! `sending` state from +500ms. Computing holds 256 bytes of the worker's
//! "memory" resource; allocating and sending hold no memory.

use quent_analyzer::event::{CombinedEventLoader, filesystem::Loader};
use quent_events::Event;
use quent_instrumentation::{ExporterOptions, FileSystemExporterOptions, FileSystemFormat};
use quent_query_engine_analyzer::ui::UiAnalyzer;
use quent_query_engine_ui::{DataFlowTimelineBinned, QueryFilter};
use quent_simulator_analyzer::{
    SimulatorUiAnalyzer,
    schema::{PlanEvent, Simulator, SimulatorEvent},
};
use quent_simulator_fixed as fixed;
use quent_simulator_instrumentation as instrumentation;
use quent_ui::{
    fsm::FsmTypeSelection,
    timeline::{categorical::CategoricalTimelineRequest, request::TimelineConfig},
};
use uuid::Uuid;

type SimulatorContext = instrumentation::Context<instrumentation::Simulator>;

fn fixed_events() -> Vec<Event<SimulatorEvent>> {
    let output = tempfile::tempdir().unwrap();
    let ctx = SimulatorContext::try_new(ExporterOptions::FileSystem(
        FileSystemExporterOptions::new(FileSystemFormat::Ndjson, output.path().to_path_buf()),
    ))
    .unwrap();
    let context_id = ctx.id();
    fixed::emit(&ctx);
    drop(ctx);
    Loader::<Simulator>::try_new(
        output.path(),
        quent_analyzer::context::ContextSet::one(context_id),
    )
    .unwrap()
    .combined_events()
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

fn fixed_analyzer() -> SimulatorUiAnalyzer {
    SimulatorUiAnalyzer::try_new(fixed::ENGINE, fixed_events().into_iter()).unwrap()
}

/// A whole-query request: 7 one-second bins over the 0–7s window.
fn request(measures: &[&str]) -> CategoricalTimelineRequest<QueryFilter> {
    CategoricalTimelineRequest {
        measures: measures.iter().map(|m| m.to_string()).collect(),
        config: TimelineConfig {
            num_bins: 7,
            start: 0.0,
            end: 7.0,
        },
        app_params: QueryFilter {
            query_id: fixed::QUERY,
        },
    }
}

fn bins<'a>(
    binned: &'a DataFlowTimelineBinned,
    operator: Uuid,
    measure: &str,
    state: &str,
    dimension: &str,
) -> Option<&'a Vec<f64>> {
    binned
        .operators
        .get(&operator)?
        .values
        .get(measure)?
        .get(state)?
        .get(dimension)
}

#[test]
fn declares_states_dimensions_and_measures() {
    let analyzer = fixed_analyzer();
    let result = analyzer.data_flow_timeline(request(&[])).unwrap();

    let bundle = analyzer.query_bundle(fixed::QUERY).unwrap();
    assert_eq!(bundle.entities.recorded_fsm_paths, ["Task"]);
    let resources = &bundle.entities.resource_types;
    assert_eq!(resources["HostMemory"].schema_path, "HostMemory");
    assert_eq!(
        resources["HostMemory"].capacity_quantities["bytes"],
        "bytes"
    );
    assert_eq!(
        resources["TaskExecutorThread"].capacity_quantities["unit"],
        "unit"
    );
    assert_eq!(
        bundle.entities.resource_group_types["Engine"].contains_resource_types,
        ["TaskExecutorThread", "HostMemory", "NetworkChannel"]
    );
    assert_eq!(result.decl.entity_type_name, "Task");
    assert_eq!(result.decl.dimension_name, "Data location");
    // Both workers' memory resources share the instance name "memory"; the
    // no-memory key comes last.
    assert_eq!(
        result
            .decl
            .dimension_keys
            .iter()
            .map(|k| k.key.as_str())
            .collect::<Vec<_>>(),
        ["memory", "none"]
    );
    assert_eq!(
        result
            .decl
            .measures
            .iter()
            .map(|m| (m.name.as_str(), m.quantity.as_str()))
            .collect::<Vec<_>>(),
        [("tasks", "unit"), ("bytes", "bytes")]
    );
    assert_eq!(bundle.quantity_specs["bytes"].symbol, "B");
    assert_eq!(result.config.num_bins, 7);
}

/// Task filters include optional claims even when the recording has no GPUs.
#[test]
fn task_filters_follow_declared_usages() {
    let bundle = fixed_analyzer().query_bundle(fixed::QUERY).unwrap();
    let resources = &bundle.entities.resource_types;
    assert_eq!(
        resources["GpuMemory"].display_order,
        [FsmTypeSelection::All, FsmTypeSelection::Type("Task".into())]
    );
    assert_eq!(resources["Storage"].display_order, [FsmTypeSelection::All]);
}

/// Only parent operators in the selected query receive a task's activity.
#[test]
fn limits_parent_operators_to_the_selected_query() {
    let other_query = Uuid::max();
    let other_events = fixed_events()
        .into_iter()
        .filter(|event| event.id == fixed::QUERY)
        .map(|event| Event::new(other_query, event.timestamp, event.data));

    // Move worker 1's plan to the second query without changing its operator references.
    let mut events = fixed_events();
    for event in &mut events {
        if event.id == fixed::PHYSICAL_PLAN_W1
            && let SimulatorEvent::Plan(PlanEvent::Declaration { parent, .. }) = &mut event.data
        {
            parent.query_id.target = other_query;
            parent.plan_id = None;
        }
    }
    events.extend(other_events);
    let analyzer = SimulatorUiAnalyzer::try_new(fixed::ENGINE, events.into_iter()).unwrap();

    let original = analyzer.data_flow_timeline(request(&["tasks"])).unwrap();
    assert!(original.operators.contains_key(&fixed::LOG_SCAN));

    let mut request = request(&["tasks"]);
    request.app_params.query_id = other_query;
    let other = analyzer.data_flow_timeline(request).unwrap();
    assert!(other.operators.contains_key(&fixed::PHYS_SCAN_FILTER_W1));
    assert!(!other.operators.contains_key(&fixed::LOG_SCAN));
}

#[test]
fn distributes_scan_filter_tasks_over_states_and_locations() {
    let analyzer = fixed_analyzer();
    let result = analyzer.data_flow_timeline(request(&[])).unwrap();

    // Two tasks allocating (no memory) for 0.25s each within bin 1.
    assert_eq!(
        bins(
            &result,
            fixed::PHYS_SCAN_FILTER_W0,
            "tasks",
            "allocating",
            "none"
        )
        .unwrap()[..],
        [0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]
    );
    // Two tasks computing in memory for 0.75s each within bin 1.
    assert_eq!(
        bins(
            &result,
            fixed::PHYS_SCAN_FILTER_W0,
            "tasks",
            "computing",
            "memory"
        )
        .unwrap()[..],
        [0.0, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0]
    );
    // 2 tasks x 256 bytes x 0.75 bin fraction.
    assert_eq!(
        bins(
            &result,
            fixed::PHYS_SCAN_FILTER_W0,
            "bytes",
            "computing",
            "memory"
        )
        .unwrap()[..],
        [0.0, 384.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    );
    // Queueing is zero-duration in this scenario: filtered out as all-zero.
    assert!(
        bins(
            &result,
            fixed::PHYS_SCAN_FILTER_W0,
            "tasks",
            "queueing",
            "none"
        )
        .is_none()
    );
}

#[test]
fn sending_state_counts_without_memory_location() {
    let analyzer = fixed_analyzer();
    let result = analyzer.data_flow_timeline(request(&[])).unwrap();

    // TASK_6/TASK_7: allocating 2.0-2.25, computing 2.25-2.5, sending 2.5-3.0.
    assert_eq!(
        bins(
            &result,
            fixed::PHYS_PARTIAL_AGG_W1,
            "tasks",
            "allocating",
            "none"
        )
        .unwrap()[..],
        [0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0]
    );
    assert_eq!(
        bins(
            &result,
            fixed::PHYS_PARTIAL_AGG_W1,
            "tasks",
            "computing",
            "memory"
        )
        .unwrap()[..],
        [0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0]
    );
    // The channel usage during sending is not a memory resource: location "none".
    assert_eq!(
        bins(
            &result,
            fixed::PHYS_PARTIAL_AGG_W1,
            "tasks",
            "sending",
            "none"
        )
        .unwrap()[..],
        [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]
    );
    assert_eq!(
        bins(
            &result,
            fixed::PHYS_PARTIAL_AGG_W1,
            "bytes",
            "computing",
            "memory"
        )
        .unwrap()[..],
        [0.0, 0.0, 128.0, 0.0, 0.0, 0.0, 0.0]
    );
}

#[test]
fn measures_filter_restricts_response_and_decl() {
    let analyzer = fixed_analyzer();
    let result = analyzer.data_flow_timeline(request(&["tasks"])).unwrap();

    assert_eq!(
        result
            .decl
            .measures
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        ["tasks"]
    );
    assert!(
        bins(
            &result,
            fixed::PHYS_SCAN_FILTER_W0,
            "tasks",
            "computing",
            "memory"
        )
        .is_some()
    );
    assert!(
        bins(
            &result,
            fixed::PHYS_SCAN_FILTER_W0,
            "bytes",
            "computing",
            "memory"
        )
        .is_none()
    );
}

#[test]
fn unknown_measures_are_an_error() {
    let analyzer = fixed_analyzer();
    assert!(analyzer.data_flow_timeline(request(&["bogus"])).is_err());
    // A typo alongside valid measures must not be silently ignored.
    assert!(
        analyzer
            .data_flow_timeline(request(&["tasks", "bogus"]))
            .is_err()
    );
}
