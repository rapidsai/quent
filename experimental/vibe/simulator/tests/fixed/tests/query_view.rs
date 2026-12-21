// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::collections::HashSet;

use quent_analyzer::event::{CombinedEventLoader, filesystem::Loader};
use quent_dynamic_attributes::DynamicValue;
use quent_events::{EntityRef, Event, EventModel, Schema};
use quent_instrumentation::{ExporterOptions, FileSystemExporterOptions, FileSystemFormat};
use quent_query_engine_analyzer::{
    AnalyzerError, QueryEngineModel,
    ui::{QuentViewer, UiAnalyzer, UiTimelineAnalyzer},
};
use quent_query_engine_ui::{OperatorFilter, QueryFilter};
use quent_schema_wasm::SchemaInspector;
use quent_simulator::{SimulationConfig, simulate};
use quent_simulator_analyzer::{
    SimulatorUiAnalyzer, Viewer,
    schema::{EngineEvent, Simulator, SimulatorEvent, WorkerEvent},
};
use quent_simulator_fixed as fixed;
use quent_simulator_instrumentation as instrumentation;
use quent_ui::timeline::{
    request::{
        BulkChunkedTimelineRequest, BulkTimelineRequest, EntityFilter,
        ResourceGroupTimelineRequest, ResourceTimelineRequest, SingleTimelineRequest,
        TimelineConfig, TimelineRequest,
    },
    response::{BulkTimelinesResponseEntry, ResourceTimeline},
};
use uuid::Uuid;

type SimulatorContext = instrumentation::Context<instrumentation::Simulator>;

fn simulator_context(output: &tempfile::TempDir) -> SimulatorContext {
    SimulatorContext::try_new(ExporterOptions::FileSystem(FileSystemExporterOptions::new(
        FileSystemFormat::Ndjson,
        output.path().to_path_buf(),
    )))
    .unwrap()
}

fn fixed_analyzer(output: &tempfile::TempDir, context: SimulatorContext) -> SimulatorUiAnalyzer {
    let dir = output.path().join(context.id().to_string());
    fixed::emit(&context);
    drop(context);
    let events = Viewer::import_events(&dir).unwrap();
    SimulatorUiAnalyzer::try_new(fixed::ENGINE, events).unwrap()
}

fn scan_memory_request(
    start: f64,
    entity_type_name: Option<String>,
) -> SingleTimelineRequest<QueryFilter, OperatorFilter> {
    SingleTimelineRequest {
        app_params: QueryFilter {
            query_id: fixed::QUERY,
        },
        entry: TimelineRequest::Resource(ResourceTimelineRequest {
            resource_id: fixed::MEMORY_W0,
            entity_filter: EntityFilter { entity_type_name },
            application: OperatorFilter {
                operator_ids: vec![fixed::PHYS_SCAN_FILTER_W0],
            },
            long_entities_threshold_s: Some(0.5),
            config: TimelineConfig {
                start,
                end: start + 2.0,
                num_bins: 2,
            },
        }),
    }
}

/// A physical port leads to its operator, execution plan and worker through the model.
#[test]
fn follows_port_to_worker() {
    let output = tempfile::tempdir().unwrap();
    let analyzer = fixed_analyzer(&output, simulator_context(&output));
    let model = analyzer.query_engine_model();
    let port = model
        .port(fixed::PORT_PHYS_SCAN_FILTER_W0_OUT.into())
        .unwrap();
    let operator = model.operator(port.operator_id.unwrap()).unwrap();
    let plan = model.plan(operator.plan_id.unwrap()).unwrap();

    assert_eq!(operator.id.uuid(), fixed::PHYS_SCAN_FILTER_W0);
    assert_eq!(operator.operator_type_name, Some("ScanFilter"));
    assert_eq!(
        operator
            .parent_operator_ids
            .iter()
            .map(|id| id.uuid())
            .collect::<Vec<_>>(),
        [fixed::LOG_SCAN, fixed::LOG_FILTER]
    );
    assert_eq!(plan.id.uuid(), fixed::PHYSICAL_PLAN_W0);
    assert_eq!(plan.worker_id.unwrap().uuid(), fixed::WORKER_0);
    assert!(model.plan_edges(plan.id).unwrap().any(|edge| {
        edge.source.uuid() == port.id.uuid()
            && edge.target.uuid() == fixed::PORT_PHYS_PARTIAL_AGG_W0_IN
    }));
}

/// Traversal includes the aggregate output that has no edge in worker 1's plan.
#[test]
fn follows_plan_to_operators_and_ports() {
    let output = tempfile::tempdir().unwrap();
    let analyzer = fixed_analyzer(&output, simulator_context(&output));
    let model = analyzer.query_engine_model();
    let operators = model
        .plan_operators(fixed::PHYSICAL_PLAN_W1.into())
        .unwrap()
        .map(|operator| operator.id.uuid())
        .collect::<HashSet<_>>();
    assert_eq!(
        operators,
        HashSet::from([fixed::PHYS_SCAN_FILTER_W1, fixed::PHYS_PARTIAL_AGG_W1])
    );

    let ports = model
        .operator_ports(fixed::PHYS_PARTIAL_AGG_W1.into())
        .unwrap()
        .map(|port| port.id.uuid())
        .collect::<HashSet<_>>();
    assert_eq!(
        ports,
        HashSet::from([
            fixed::PORT_PHYS_PARTIAL_AGG_W1_IN,
            fixed::PORT_PHYS_PARTIAL_AGG_W1_OUT
        ])
    );
}

/// Traversal reports the parent ID when it is missing or belongs to another entity type.
#[test]
fn traversal_rejects_invalid_parent_ids() {
    let output = tempfile::tempdir().unwrap();
    let analyzer = fixed_analyzer(&output, simulator_context(&output));
    let model = analyzer.query_engine_model();

    for parent in [Uuid::max(), fixed::ENGINE] {
        for error in [
            model.query_plans(parent.into()).err(),
            model.plan_operators(parent.into()).err(),
            model.operator_ports(parent.into()).err(),
        ] {
            assert!(
                matches!(error, Some(AnalyzerError::InvalidId(id)) if id == parent),
                "{error:?}"
            );
        }
    }
}

/// The mismatch error identifies the requested engine and the one in the recording.
#[test]
fn engine_mismatch_reports_expected_and_recorded_ids() {
    let expected = Uuid::max();
    let events = [Event::new(fixed::ENGINE, 20, EngineEvent::Exit.into())];
    let Err(AnalyzerError::Validation(message)) =
        SimulatorUiAnalyzer::try_new(expected, events.into_iter())
    else {
        panic!("expected an engine ID mismatch");
    };
    assert!(message.contains(&expected.to_string()), "{message}");
    assert!(message.contains(&fixed::ENGINE.to_string()), "{message}");
}

/// Worker events can extend both ends of the model span beyond the engine's own events.
#[test]
fn time_span_includes_worker_events() {
    let init = WorkerEvent::Init {
        parent_engine_id: EntityRef::new(fixed::ENGINE, ()),
        instance_name: "worker".into(),
    };
    let events = [
        Event::new(fixed::WORKER_0, 30, WorkerEvent::Exit.into()),
        Event::new(fixed::ENGINE, 20, EngineEvent::Exit.into()),
        Event::new(fixed::WORKER_0, 10, init.into()),
    ];
    let analyzer = SimulatorUiAnalyzer::try_new(fixed::ENGINE, events.into_iter()).unwrap();
    let span = analyzer.query_engine_model().time_span();
    assert_eq!((span.start(), span.end()), (10, 30));
    assert_eq!(analyzer.engine().unwrap().start_time_unix_ns, Some(20));
}

/// The model reports absolute operator activity and the UI shows it relative to the query.
#[test]
fn operator_activity_is_relative_to_the_query_in_the_ui() {
    let output = tempfile::tempdir().unwrap();
    let analyzer = fixed_analyzer(&output, simulator_context(&output));
    let model = analyzer.query_engine_model();
    assert_eq!(model.engine().uuid(), fixed::ENGINE);
    let span = model.time_span();
    assert_eq!((span.start(), span.end()), (0, 7_000_000_000));
    let mut queries = model.queries().unwrap();
    let query_id = queries.next().unwrap();
    assert_eq!(query_id.uuid(), fixed::QUERY);
    assert!(queries.next().is_none());
    assert_eq!(model.query_epoch(query_id).unwrap(), 1_000_000_000);

    let scan = fixed::PHYS_SCAN_FILTER_W0;
    let span = model.operator_active_span(scan.into()).unwrap();
    assert_eq!((span.start(), span.end()), (2_000_000_000, 3_000_000_000));
    assert!(model.operator_active_span(fixed::LOG_SCAN.into()).is_none());

    let bundle = analyzer.query_bundle(fixed::QUERY).unwrap();
    let operators = &bundle.entities.operators;
    let span = operators[&scan].active_span.unwrap();
    assert_eq!((span.start(), span.end()), (1.0, 2.0));
    assert!(operators[&fixed::LOG_SCAN].active_span.is_none());
}

/// A single timeline respects the time window, operator filter and state grouping.
#[test]
fn single_timeline_filters_memory_usage() {
    let output = tempfile::tempdir().unwrap();
    let analyzer = fixed_analyzer(&output, simulator_context(&output));
    let single = |start, name| {
        analyzer
            .single_resource_timeline(scan_memory_request(start, name))
            .unwrap()
            .data
    };

    // Two scan tasks hold 256 bytes each for three quarters of the first bin.
    let ResourceTimeline::Binned(plain) = single(1.0, None) else {
        panic!("expected total usage")
    };
    assert_eq!(plain.capacities_values["bytes"], [384.0, 0.0]);
    assert_eq!(plain.long_fsms.len(), 2);

    let ResourceTimeline::BinnedByState(keyed) = single(1.0, Some("Task".into())) else {
        panic!("expected usage by task state")
    };
    assert_eq!(
        keyed.capacities_states_values["bytes"]["computing"],
        [384.0, 0.0]
    );

    let ResourceTimeline::Binned(later) = single(2.0, None) else {
        panic!("expected total usage")
    };
    assert!(later.capacities_values.is_empty());

    let invalid = scan_memory_request(1.0, Some("Unknown".into()));
    assert!(analyzer.single_resource_timeline(invalid).is_err());
}

/// Adding an earlier window to a batch cannot introduce series in a later window.
#[test]
fn bulk_timelines_respect_each_entry_window() {
    let output = tempfile::tempdir().unwrap();
    let analyzer = fixed_analyzer(&output, simulator_context(&output));
    for filter in [None, Some("Task".into())] {
        let later = scan_memory_request(2.0, filter);
        let fetch = |entries| {
            analyzer
                .bulk_resource_timeline(BulkTimelineRequest {
                    app_params: later.app_params.clone(),
                    entries,
                })
                .unwrap()
        };
        let mut entries = std::collections::HashMap::from([("later".into(), later.entry)]);
        let alone = fetch(entries.clone());
        entries.insert("earlier".into(), scan_memory_request(1.0, None).entry);
        let together = fetch(entries);
        assert_eq!(
            serde_json::to_value(&together.entries["later"]).unwrap(),
            serde_json::to_value(&alone.entries["later"]).unwrap(),
        );
    }
}

/// Each chunk matches the corresponding bulk window, including errors for invalid filters.
#[test]
fn chunked_timelines_match_bulk_windows() {
    let output = tempfile::tempdir().unwrap();
    let analyzer = fixed_analyzer(&output, simulator_context(&output));
    let request = scan_memory_request(0.0, None);
    let entries = [
        ("total".into(), request.entry),
        (
            "by_state".into(),
            scan_memory_request(0.0, Some("Task".into())).entry,
        ),
        (
            "invalid".into(),
            scan_memory_request(0.0, Some("Unknown".into())).entry,
        ),
    ];
    // The scan tasks start at 1 s but first use memory at 1.25 s, when the last chunk ends.
    let configs = [2.0, 1.5, 0.75].map(|start| TimelineConfig {
        start,
        end: start + 0.5,
        num_bins: 2,
    });
    let chunks = analyzer
        .bulk_chunked_resource_timeline(BulkChunkedTimelineRequest {
            app_params: request.app_params.clone(),
            entries: entries.clone().into(),
            configs: configs.to_vec(),
        })
        .unwrap();
    assert_eq!(chunks.entries["invalid"].len(), configs.len());
    let BulkTimelinesResponseEntry::Ok {
        data: ResourceTimeline::Binned(total),
        ..
    } = &chunks.entries["total"][1]
    else {
        panic!("expected total usage in the second chunk");
    };
    assert_eq!(total.capacities_values["bytes"], [512.0, 512.0]);
    assert!(matches!(
        &chunks.entries["total"][2],
        BulkTimelinesResponseEntry::Ok { data: ResourceTimeline::Binned(timeline), .. }
            if timeline.capacities_values.is_empty()
    ));
    assert!(matches!(
        &chunks.entries["by_state"][2],
        BulkTimelinesResponseEntry::Ok { data: ResourceTimeline::BinnedByState(timeline), .. }
            if timeline.capacities_states_values.is_empty()
    ));

    for (i, config) in configs.into_iter().enumerate() {
        let bulk = analyzer
            .bulk_resource_timeline(BulkTimelineRequest {
                app_params: request.app_params.clone(),
                entries: entries
                    .clone()
                    .map(|(key, entry)| (key, entry.with_config(config)))
                    .into(),
            })
            .unwrap();
        assert!(matches!(
            &bulk.entries["invalid"],
            BulkTimelinesResponseEntry::Error { message } if message.contains("Unknown")
        ));
        for (key, _) in &entries {
            assert_eq!(
                serde_json::to_value(&chunks.entries[key][i]).unwrap(),
                serde_json::to_value(&bulk.entries[key]).unwrap(),
            );
        }
    }
}

/// Single and bulk group timelines exclude workers that did not run the query.
#[test]
fn group_timelines_exclude_idle_workers() {
    let output = tempfile::tempdir().unwrap();
    let context = simulator_context(&output);
    let idle = Uuid::from_u128(100);
    quent_time::set_timestamp(0);
    context
        .observer::<instrumentation::Worker>()
        .handle_with_id(idle)
        .init(instrumentation::EntityRef::new(fixed::ENGINE, ()), "idle")
        .unwrap();
    quent_time::set_timestamp(0);
    context
        .observer::<instrumentation::HostMemory>()
        .handle_with_id(Uuid::from_u128(101))
        .declaration("memory", instrumentation::EntityRef::new(idle, ()))
        .unwrap();
    let analyzer = fixed_analyzer(&output, context);
    let app_params = QueryFilter {
        query_id: fixed::QUERY,
    };
    let entry = |resource_group_id| {
        TimelineRequest::ResourceGroup(ResourceGroupTimelineRequest {
            resource_group_id,
            resource_type_name: "HostMemory".into(),
            long_entities_threshold_s: None,
            entity_filter: EntityFilter {
                entity_type_name: None,
            },
            app_params: OperatorFilter {
                operator_ids: vec![],
            },
            config: TimelineConfig {
                start: 0.0,
                end: 7.0,
                num_bins: 7,
            },
        })
    };

    let single = |worker| {
        analyzer.single_resource_timeline(SingleTimelineRequest {
            app_params: app_params.clone(),
            entry: entry(worker),
        })
    };
    single(fixed::WORKER_0).unwrap();
    assert!(matches!(single(idle), Err(AnalyzerError::InvalidId(id)) if id == idle));
    let bulk = analyzer.bulk_resource_timeline(BulkTimelineRequest {
        app_params,
        entries: [("memory".into(), entry(idle))].into(),
    });
    assert!(matches!(bulk, Err(AnalyzerError::InvalidId(id)) if id == idle));
}

#[test]
fn builds_each_query_view_when_queries_share_resources() {
    let output = tempfile::tempdir().unwrap();
    let context = simulator_context(&output);
    let context_id = context.id();
    simulate(
        context,
        SimulationConfig {
            num_queries: 2,
            num_tasks: 1,
            num_workers: 1,
            num_threads: 1,
            num_gpus: 1,
            ..SimulationConfig::default()
        },
    );

    let context_dir = output.path().join(context_id.to_string());
    let inventory = Viewer::context_inventory(&context_dir).unwrap();
    let engine_id = inventory.analysis_target_ids.into_iter().next().unwrap();
    let events = Loader::<Simulator>::try_new(
        output.path(),
        quent_analyzer::context::ContextSet::one(context_id),
    )
    .unwrap()
    .combined_events()
    .unwrap()
    .collect::<Result<Vec<Event<SimulatorEvent>>, _>>()
    .unwrap();
    let analyzer = SimulatorUiAnalyzer::try_new(engine_id, events.into_iter()).unwrap();
    let engine = analyzer.engine().unwrap();
    for (key, value) in [
        ("workers", 1),
        ("threads_per_worker", 1),
        ("gpus_per_worker", 1),
        ("num_workloads", 1),
        ("num_queries", 2),
    ] {
        assert!(engine.custom_attributes.iter().any(|attribute| {
            attribute.key == key && attribute.value.as_ref() == Some(&DynamicValue::U64(value))
        }));
    }
    assert_eq!(
        SimulatorUiAnalyzer::engine_initial_group_by_attribute().as_deref(),
        Some("workers")
    );
    assert_eq!(
        analyzer.query_initial_group_by_attribute().as_deref(),
        Some("workload")
    );

    let queries = analyzer.queries().unwrap();
    assert_eq!(queries.len(), 2);
    assert!(queries.iter().all(|query| {
        query
            .custom_attributes
            .iter()
            .any(|attribute| attribute.key == "workload")
    }));
    let mut query_indexes = queries
        .iter()
        .flat_map(|query| &query.custom_attributes)
        .filter_map(
            |attribute| match (attribute.key.as_str(), attribute.value.as_ref()) {
                ("query_index", Some(DynamicValue::U64(value))) => Some(*value),
                _ => None,
            },
        )
        .collect::<Vec<_>>();
    query_indexes.sort_unstable();
    assert_eq!(query_indexes, vec![0, 1]);

    let mut seen_plans = HashSet::new();
    for query_id in queries.into_iter().map(|query| query.id) {
        let plans = analyzer
            .query_engine_model()
            .query_plans(query_id.into())
            .unwrap();
        let plan_ids = plans.map(|plan| plan.id.uuid()).collect::<Vec<_>>();
        // Each query has one logical plan and one physical plan for the shared worker.
        assert_eq!(plan_ids.len(), 2);
        assert!(plan_ids.iter().all(|&id| seen_plans.insert(id)));

        let bundle = analyzer.query_bundle(query_id).unwrap();
        assert_eq!(bundle.query_id, query_id);
        let entities = &bundle.entities;
        assert_eq!(entities.plans.len(), plan_ids.len());
        assert!(plan_ids.iter().all(|id| entities.plans.contains_key(id)));
        for operator in entities.operators.values() {
            assert!(entities.plans.contains_key(&operator.plan_id.unwrap()));
        }
        assert!(!entities.ports.is_empty());
        for port in entities.ports.values() {
            assert!(entities.operators.contains_key(&port.operator_id.unwrap()));
        }
        assert!(
            entities
                .operators
                .values()
                .any(|operator| operator.active_span.is_some())
        );

        let json = serde_json::to_vec(&bundle).unwrap();
        let mut response: serde_json::Value = serde_json::from_slice(&json).unwrap();
        let schema = response["schema"].take();
        assert!(schema.is_object());

        // TypeScript's openSchema passes the schema object to the inspector as JSON text.
        let inspector = SchemaInspector::open(&schema.to_string()).unwrap();
        let schema: Schema = serde_json::from_value(schema).unwrap();
        assert_eq!(&schema, Simulator::schema());
        assert_eq!(inspector.name(), schema.name().to_string());
    }
}
