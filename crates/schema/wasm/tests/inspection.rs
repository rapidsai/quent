// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_schema_wasm::{
    DagRoleKind, DataTypeKind, EntityView, OsRole, ResourceCapacityKind, ResourceRecordKind,
    SchemaInspector, SchemaPath,
};

fn open_yaml(yaml: &str) -> SchemaInspector {
    SchemaInspector::open_from_yaml(yaml).unwrap()
}

fn entity(schema: &SchemaInspector, name: &str) -> EntityView {
    schema.entity(vec![name.to_owned()]).unwrap()
}

fn segments(path: &SchemaPath) -> Vec<String> {
    let mut segments = path.namespace();
    segments.push(path.name());
    segments
}

#[test]
fn state_usages_resolve_to_the_declared_resources_and_records() {
    let schema = open_yaml(include_str!(
        "../../../yaml/examples/bounded-resource/model.yaml"
    ));
    let memory = entity(&schema, "Memory");
    let resource = memory.resource().unwrap().unwrap();
    assert!(!resource.is_unit());
    let capacities = resource.capacities();
    assert_eq!(capacities.len(), 1);
    assert!(matches!(
        capacities[0].kind,
        ResourceCapacityKind::Occupancy
    ));
    assert!(capacities[0].bounded);
    let bounds = memory
        .event("resized")
        .unwrap()
        .field("limits")
        .unwrap()
        .data_type()
        .record_path()
        .unwrap();
    let bounds = schema
        .record(segments(&bounds))
        .unwrap()
        .resource()
        .unwrap()
        .unwrap();
    assert!(matches!(bounds.kind(), ResourceRecordKind::Bounds));
    assert_eq!(bounds.resource().name(), "Memory");
    let fsm = entity(&schema, "Task").fsm().unwrap().unwrap();
    assert_eq!(fsm.initial_state(), "running");
    assert_eq!(fsm.transitions()[0].target, "completed");
    let states = fsm.states();
    let running = states
        .iter()
        .find(|state| state.name() == "running")
        .unwrap();
    assert!(!running.final_state);
    let usage = &running.usages().unwrap()[0];
    assert_eq!(usage.field(), "memory");
    assert!(matches!(
        schema
            .record(segments(&usage.record()))
            .unwrap()
            .resource()
            .unwrap()
            .unwrap()
            .kind(),
        ResourceRecordKind::Usage
    ));
    assert_eq!(usage.resource().name(), "Memory");
    assert!(
        states
            .iter()
            .any(|state| state.name() == "completed" && state.final_state)
    );
}

#[test]
fn dag_fields_and_reference_annotations_have_separate_roles() {
    let schema = open_yaml(include_str!("../../../yaml/examples/dag/model.yaml"));
    let edge = entity(&schema, "PlanEdge");
    assert!(matches!(edge.dag_role().unwrap(), Some(DagRoleKind::Edge)));
    let field = edge.event("connected").unwrap().field("source").unwrap();
    assert!(matches!(
        field.dag_role().unwrap(),
        Some(DagRoleKind::Source)
    ));
    assert_eq!(
        field
            .data_type()
            .reference_target()
            .unwrap()
            .unwrap()
            .name(),
        "Operator"
    );
}

#[test]
fn os_roles_and_tree_parents_resolve_through_event_fields() {
    let schema = open_yaml(include_str!(
        "../../../yaml/examples/operating-system/model.yaml"
    ));
    let thread = entity(&schema, "Thread");
    let roles = thread.os_roles();
    assert!(matches!(roles[0].role, OsRole::Thread));
    let event = thread.event(&roles[0].event).unwrap();
    let path = event
        .field(&roles[0].field)
        .unwrap()
        .data_type()
        .record_path()
        .unwrap();
    assert_eq!(path.namespace(), ["quent", "os"]);
    assert!(matches!(
        schema.record(segments(&path)).unwrap().os_role(),
        Some(OsRole::Thread)
    ));
    let parent = event.field("process").unwrap().data_type();
    assert!(parent.is_tree_reference());
    assert_eq!(
        parent.reference_target().unwrap().unwrap().name(),
        "Process"
    );
}

#[test]
fn logs_and_metrics_identify_their_event_definitions() {
    let schema = open_yaml(include_str!("../../../yaml/examples/log-sink/model.yaml"));
    let log = entity(&schema, "AppLog").log().unwrap().unwrap();
    assert_eq!(log.levels(), ["trace", "debug", "info", "warning", "error"]);
    let schema = open_yaml(include_str!(
        "../../../yaml/examples/metric-stream/model.yaml"
    ));
    let entity = entity(&schema, "QueueDepth");
    let metric = entity.metric().unwrap().unwrap();
    assert_eq!(metric.unit().as_deref(), Some("{item}"));
    for sample in metric.samples() {
        let value = entity.event(&sample).unwrap().field("value").unwrap();
        assert!(matches!(value.data_type().kind(), DataTypeKind::U64));
    }
}

#[test]
fn nested_types_and_opaque_entries_survive_inspection() {
    let schema = SchemaInspector::open(include_str!("fixtures/nested.json")).unwrap();
    let annotations = schema.annotations();
    assert!(annotations.metadata_entry("unknown").is_none());
    assert_eq!(annotations.metadata_entry("absent").unwrap().data, None);
    assert_eq!(
        annotations.metadata_entry("empty").unwrap().data.as_deref(),
        Some("")
    );

    let entity = schema.entity(vec!["io".into(), "Stream".into()]).unwrap();
    assert!(schema.entity(vec![]).is_none());
    assert!(schema.entity(vec!["io::Stream".into()]).is_none());
    let event = entity.event("append").unwrap();
    let items = event.field("items").unwrap().data_type();
    assert!(matches!(items.kind(), DataTypeKind::List));
    let optional = items.element_type().unwrap();
    assert!(matches!(optional.kind(), DataTypeKind::Option));
    let path = optional.element_type().unwrap().record_path().unwrap();
    assert_eq!(
        schema.record(segments(&path)).unwrap().path().name(),
        "Sample"
    );
    let owner = event.field("owner").unwrap();
    assert!(owner.annotations().constraint("target").is_none());
    let reference = owner.data_type();
    assert_eq!(
        reference
            .annotations()
            .unwrap()
            .constraint("target")
            .unwrap()
            .data
            .as_deref(),
        Some("io::Stream")
    );
    assert!(matches!(
        reference.reference_data().unwrap().kind(),
        DataTypeKind::Uuid
    ));
    drop(schema);
    assert_eq!(entity.path().namespace(), ["io"]);
}
