// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::collections::HashSet;

use quent_analyzer::{
    EntityHandle,
    event::{CombinedEventLoader, filesystem::Loader},
};
use quent_dynamic_attributes::DynamicValue;
use quent_events::{Event, EventModel, Schema};
use quent_instrumentation::{ExporterOptions, FileSystemExporterOptions, FileSystemFormat};
use quent_query_engine_analyzer::{
    EngineEntity, QueryEngineModel, QueryEntity,
    ui::{QuentViewer, UiAnalyzer},
};
use quent_schema_wasm::SchemaInspector;
use quent_simulator::{SimulationConfig, simulate};
use quent_simulator_analyzer::schema::{Simulator, SimulatorEvent};
use quent_simulator_analyzer::{SimulatorUiAnalyzer, Viewer};
use quent_simulator_instrumentation as instrumentation;

type SimulatorContext = instrumentation::Context<instrumentation::Simulator>;

#[test]
fn builds_each_query_view_when_queries_share_resources() {
    let output = tempfile::tempdir().unwrap();
    let context = SimulatorContext::try_new(ExporterOptions::FileSystem(
        FileSystemExporterOptions::new(FileSystemFormat::Ndjson, output.path().to_path_buf()),
    ))
    .unwrap();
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
    let engine = analyzer
        .query_engine_model()
        .engine()
        .unwrap()
        .to_ui()
        .unwrap();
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

    let queries = analyzer
        .query_engine_model()
        .queries()
        .unwrap()
        .map(|query| query.to_ui().unwrap())
        .collect::<Vec<_>>();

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
        let plans = analyzer.query_engine_model().query_plans(query_id).unwrap();
        let plan_ids = plans.map(|plan| plan.id().uuid()).collect::<Vec<_>>();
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
