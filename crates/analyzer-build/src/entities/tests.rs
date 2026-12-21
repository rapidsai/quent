// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_schema::{
    Cardinality, DataType,
    test_utils::{entity, event, event_with, field, record, schema},
};

use crate::{EntityStoreImplementations, GenerateError, Options, generate_str};

#[test]
fn entity_access_uses_external_payload_path() {
    use quent_schema::builder::{AnnotationsBuilder, EntityBuilder};

    let annotations = AnnotationsBuilder::new()
        .with_metadata(
            "quent.codegen.rust.type",
            Some("::shared_types::SharedEvent".to_owned()),
        )
        .build()
        .unwrap();
    let entity = EntityBuilder::try_new("Jobs::Task")
        .unwrap()
        .with_annotations(annotations)
        .with_event(event("updated", [field("name", DataType::String)]))
        .build()
        .unwrap();
    let source = generate_str(&schema("Demo", [entity], []), &Options::default()).unwrap();

    assert!(source.contains("::quent_analyzer::Timestamped<::shared_types::SharedEvent>"));
    assert!(source.contains("::shared_types::SharedEvent::Updated"));
    assert!(!source.contains("pub enum TaskEvent"));
    assert!(!source.contains("TaskEvent::"));
}

#[test]
fn generation_defaults_to_native_and_is_independent_of_loading() {
    let schema = schema(
        "Demo",
        [entity(
            "Task",
            [
                event("created", []),
                event_with(
                    "updated",
                    Cardinality::Multi,
                    [field("name", DataType::String)],
                ),
            ],
        )],
        [],
    );
    let options = Options {
        events: crate::EventOptions {
            combined_event: false,
            ..crate::Options::default().events
        },
        filesystem: false,
        ..Options::default()
    };
    let source = generate_str(&schema, &options).unwrap();
    assert!(!source.contains("pub type TaskStore"));
    assert!(source.contains("pub mod task"));
    assert!(source.contains("pub struct DemoStore"));
    assert!(source.contains("pub enum DemoEntityId"));
    assert!(!source.contains("pub fn walk_tree"));
    assert!(!source.contains("pub mod entity_events"));
    assert!(!source.contains("pub use self::entity_events"));
    let source = generate_str(
        &schema,
        &Options {
            events: crate::EventOptions {
                combined_event: false,
                ..crate::Options::default().events
            },
            entity_store: EntityStoreImplementations { native: false },
            filesystem: false,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(!source.contains("pub mod task"));
    assert!(!source.contains("pub struct DemoStore"));
    assert!(!source.contains("pub enum DemoEntityId"));
    assert!(!source.contains("pub trait TaskEvents"));
    assert!(!source.contains("pub struct CreatedHandle"));
    assert!(!source.contains("pub type TaskStore"));
    let source = generate_str(
        &schema,
        &Options {
            events: crate::EventOptions {
                debug: false,
                ..options.events
            },
            entity_store: EntityStoreImplementations { native: true },
            ..options
        },
    )
    .unwrap();
    assert!(source.contains("pub trait TaskEvents"));
    assert!(!source.contains("pub type NativeTaskEvents"));
    assert!(source.contains("pub struct CreatedHandle"));
    assert!(source.contains("pub struct UpdatedHandle"));
    assert!(!source.contains("filesystem::Model"));
    assert!(!source.contains("pub enum DemoEvent"));
    assert!(!source.contains("derive(Debug)"));
    assert!(!source.contains("CreatedPayload"));
    assert!(!source.contains("UpdatedPayload"));
}

fn assert_name_conflict(schema: quent_schema::Schema) {
    let result = generate_str(
        &schema,
        &Options {
            events: crate::EventOptions {
                combined_event: false,
                ..crate::Options::default().events
            },
            filesystem: false,
            ..Options::default()
        },
    );
    assert!(
        matches!(
            result,
            Err(GenerateError::EntityEventsNameConflict { .. }
                | GenerateError::EventModel(quent_events_build::Error::NameCollision { .. }))
        ),
        "expected a name conflict, got {result:?}"
    );
}

#[test]
fn rejects_namespace_conflicts() {
    for names in [["Worker", "Worker::Child"], ["Foo::Task", "foo::Worker"]] {
        assert_name_conflict(schema(
            "Demo",
            names.map(|name| entity(name, [event("created", [])])),
            [],
        ));
    }
}

#[test]
fn rejects_normalized_event_name_conflicts() {
    assert_name_conflict(schema(
        "Demo",
        [entity(
            "Task",
            [event("first_name", []), event("FirstName", [])],
        )],
        [],
    ));
}

#[test]
fn rejects_field_accessor_name_conflicts() {
    for (names, data_type) in [
        (["field_name", "FieldName"], DataType::String),
        (["timestamp", "field_timestamp"], DataType::U64),
    ] {
        assert_name_conflict(schema(
            "Demo",
            [entity(
                "Task",
                [event(
                    "created",
                    names.map(|name| field(name, data_type.clone())),
                )],
            )],
            [],
        ));
    }
}

#[test]
fn rejects_reserved_event_names() {
    for name in [
        "id",
        "earliest_timestamp",
        "latest_timestamp",
        "time_span",
        "num_events",
        "event_sequence",
        "event_index",
    ] {
        assert_name_conflict(schema("Demo", [entity("Task", [event(name, [])])], []));
    }
}

#[test]
fn entity_modules_keep_store_types_separate_from_schema_types() {
    let schema = schema(
        "Demo",
        [
            entity("Task", [event("created", [])]),
            entity("NativeTask", [event("created", [])]),
            entity("TaskEvents", [event("created", [])]),
            entity("Nested::Task", [event("created", [])]),
            entity("Nested::TaskStore", [event("created", [])]),
            entity("EntityEvents::Task", [event("created", [])]),
        ],
        [record("TaskEventIndex", [])],
    );
    generate_str(&schema, &Options::default()).unwrap();
}

fn fsm_entity(final_state: &str) -> quent_schema::Entity {
    quent_fsm::FsmEntityBuilder::new("Task".parse::<quent_schema::Path>().unwrap())
        .with_states([
            quent_fsm::StateDecl {
                name: "ready".parse().unwrap(),
                attributes: vec![],
                to: vec![final_state.parse().unwrap()],
                initial: true,
            },
            quent_fsm::StateDecl {
                name: final_state.parse().unwrap(),
                attributes: vec![],
                to: vec![],
                initial: false,
            },
        ])
        .build()
        .unwrap()
}

#[test]
fn rejects_fsm_accessor_and_transition_handle_name_conflicts() {
    for name in [
        "num_states",
        "is_valid",
        "is_empty",
        "transition",
        "transitions",
        "state",
        "states",
        "first",
        "last",
        "task_transition",
    ] {
        assert_name_conflict(schema("Demo", [fsm_entity(name)], []));
    }
}

#[test]
fn rejects_conflicts_with_prefixed_resource_event_accessors() {
    use quent_schema::builder::{AnnotationsBuilder, EntityBuilder};

    let definition = quent_resource::Resource::Definition(Default::default());
    let annotations = AnnotationsBuilder::new()
        .with_constraint(
            quent_resource::Resource::NAME,
            Some(definition.constraint_data().unwrap()),
        )
        .build()
        .unwrap();
    let events = [event("capacities", []), event("event_capacities", [])];
    generate_str(
        &schema("Demo", [entity("Memory", events.clone())], []),
        &Options::default(),
    )
    .unwrap();
    let memory = EntityBuilder::try_new("Memory")
        .unwrap()
        .with_annotations(annotations)
        .with_events(events)
        .build()
        .unwrap();
    assert_name_conflict(schema("Demo", [memory], []));
}

#[test]
fn rejects_fsm_field_accessor_name_conflicts() {
    for name in [
        "name",
        "sequence",
        "is_initial",
        "is_final",
        "is_valid_next",
    ] {
        for reverse in [false, true] {
            let mut attributes = vec![
                field(name, DataType::String),
                field(&format!("field_{name}"), DataType::String),
            ];
            if reverse {
                attributes.reverse();
            }
            generate_str(
                &schema(
                    "Demo",
                    [entity("Task", [event("ready", attributes.clone())])],
                    [],
                ),
                &Options::default(),
            )
            .unwrap();
            let task =
                quent_fsm::FsmEntityBuilder::new("Task".parse::<quent_schema::Path>().unwrap())
                    .with_states([
                        quent_fsm::StateDecl {
                            name: "ready".parse().unwrap(),
                            attributes,
                            to: vec!["done".parse().unwrap()],
                            initial: true,
                        },
                        quent_fsm::StateDecl {
                            name: "done".parse().unwrap(),
                            attributes: vec![],
                            to: vec![],
                            initial: false,
                        },
                    ])
                    .build()
                    .unwrap();
            assert_name_conflict(schema("Demo", [task], []));
        }
    }
}

#[test]
fn ref_tree_generation_requires_native_store_and_schema_constraint() {
    use quent_schema::builder::AnnotationsBuilder;
    for ref_tree in [false, true] {
        let mut annotations = AnnotationsBuilder::new()
            .with_constraint("quent.ref-target.v0.1.0", Some("Root".to_owned()));
        if ref_tree {
            annotations = annotations.with_constraint("quent.ref-tree.v0.1.0", None);
        }
        let parent = DataType::EntityRef {
            data: None,
            annotations: annotations.build().unwrap(),
        };
        let schema = schema(
            "Demo",
            [
                entity("Root", [event("created", [])]),
                entity(
                    "Nested::Child",
                    [event(
                        "created",
                        [field(
                            "parent",
                            DataType::Option(Box::new(quent_schema::test_utils::record_type(
                                "Parent",
                            ))),
                        )],
                    )],
                ),
            ],
            [record("Parent", [field("reference", parent)])],
        );
        for native in [false, true] {
            let source = generate_str(
                &schema,
                &Options {
                    filesystem: false,
                    entity_store: EntityStoreImplementations { native },
                    ..Options::default()
                },
            )
            .unwrap();
            let generates_ref_tree = native && ref_tree;
            assert_eq!(
                source
                    .matches("::quent_analyzer::ref_tree::RefTreeEntityMarker")
                    .count(),
                if generates_ref_tree { 2 } else { 0 }
            );
            assert_eq!(
                source.contains("::quent_analyzer::ref_tree::RefTreeIndex"),
                generates_ref_tree
            );
            assert_eq!(
                source.contains("pub fn build_ref_tree_index"),
                generates_ref_tree
            );
        }
    }
}

#[test]
fn entity_annotation_does_not_enable_ref_tree_generation() {
    use quent_schema::builder::{AnnotationsBuilder, EntityBuilder};

    let task = EntityBuilder::try_new("Task")
        .unwrap()
        .with_event(event("parent_id", []))
        .with_annotations(
            AnnotationsBuilder::new()
                .with_constraint("quent.ref-tree.v0.1.0", None)
                .build()
                .unwrap(),
        )
        .build()
        .unwrap();
    let source = generate_str(&schema("Demo", [task], []), &Options::default()).unwrap();

    assert!(source.contains("fn parent_id(&self)"));
    assert!(!source.contains("pub fn build_ref_tree_index"));
}

#[test]
fn rejects_cyclic_parent_type_graphs_during_generation() {
    use quent_schema::builder::AnnotationsBuilder;
    let reference = |target: &str| DataType::EntityRef {
        data: None,
        annotations: AnnotationsBuilder::new()
            .with_constraint("quent.ref-target.v0.1.0", Some(target.to_owned()))
            .with_constraint("quent.ref-tree.v0.1.0", None)
            .build()
            .unwrap(),
    };
    for entities in [
        vec![entity(
            "A",
            [event("created", [field("parent", reference("A"))])],
        )],
        vec![
            entity("A", [event("created", [field("parent", reference("B"))])]),
            entity("B", [event("created", [field("parent", reference("A"))])]),
        ],
    ] {
        let schema = schema("Demo", entities, []);
        for native in [false, true] {
            let opts = Options {
                entity_store: EntityStoreImplementations { native },
                ..Options::default()
            };
            assert!(matches!(
                generate_str(&schema, &opts),
                Err(GenerateError::RefTree(_))
            ));
        }
    }
}
