// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_schema::{
    Cardinality, DataType, Schema,
    builder::AnnotationsBuilder,
    test_utils::{entity, event, event_with, field, record, record_type},
};

fn task() -> quent_schema::Entity {
    quent_fsm::FsmEntityBuilder::new("Nested::type::Task".parse::<quent_schema::Path>().unwrap())
        .with_states(
            [
                ("type", vec!["running"], true),
                ("running", vec!["running", "done", "failed", "key"], false),
                ("done", vec![], false),
                ("failed", vec![], false),
                ("key", vec![], false),
            ]
            .map(|(name, to, initial)| {
                let mut attributes = vec![field("label", DataType::String)];
                if name == "key" {
                    attributes.extend([
                        field("name", DataType::String),
                        field("sequence", DataType::U16),
                        field("is_final", DataType::Bool),
                        field("is_initial", DataType::Bool),
                        field("is_valid_next", DataType::Bool),
                        field("timestamp", DataType::U64),
                    ]);
                }
                quent_fsm::StateDecl {
                    name: name.parse().unwrap(),
                    attributes,
                    to: to.into_iter().map(|name| name.parse().unwrap()).collect(),
                    initial,
                }
            }),
        )
        .build()
        .unwrap()
}

fn reference(target: &str, data: Option<DataType>) -> DataType {
    DataType::EntityRef {
        data: data.map(Box::new),
        annotations: AnnotationsBuilder::new()
            .with_constraint("quent.ref-target.v0.1.0", Some(target.to_owned()))
            .build()
            .unwrap(),
    }
}

pub(super) fn schema() -> Schema {
    quent_schema::test_utils::schema(
        "ScopedEvents",
        [
            task(),
            entity("Parent", [event("created", [])]),
            entity(
                "Worker",
                [event("renamed", [field("string", DataType::String)])],
            ),
            entity("EntityEvents::Legacy", [event("created", [])]),
            entity("Stream", [event_with("tick", Cardinality::Multi, [])]),
            entity(
                "Nested::type::Worker",
                [
                    event(
                        "type",
                        [
                            field("string", DataType::String),
                            field("option", DataType::Option(Box::new(DataType::String))),
                            field("vec", DataType::List(Box::new(DataType::String))),
                            field("some", DataType::Bool),
                            field("type", DataType::String),
                            field("http2_code", DataType::U16),
                            field("uuid", DataType::Uuid),
                            field("attributes", DataType::DynamicRecord),
                            field("shared", record_type("Shared")),
                            field("local", record_type("Nested::Record")),
                            field("parent", reference("Parent", None)),
                            field(
                                "peers",
                                DataType::List(Box::new(reference(
                                    "Parent",
                                    Some(record_type("Shared")),
                                ))),
                            ),
                        ],
                    ),
                    event("renamed", [field("string", DataType::String)]),
                    event("properties", []),
                    event("parent_id", []),
                    event("key", []),
                    event(
                        "metadata",
                        [
                            field("id", DataType::U64),
                            field("timestamp", DataType::U64),
                            field("data", DataType::String),
                            field("event_id", DataType::String),
                            field("event_timestamp", DataType::String),
                            field("field_0", DataType::String),
                        ],
                    ),
                    event_with(
                        "update",
                        Cardinality::Multi,
                        [field("string", DataType::String)],
                    ),
                ],
            ),
        ],
        [
            record("Shared", [field("label", DataType::String)]),
            record("Nested::Record", [field("count", DataType::U64)]),
        ],
    )
}

pub(super) fn tree_schema() -> Schema {
    fn parent(target: &str) -> DataType {
        DataType::EntityRef {
            data: None,
            annotations: AnnotationsBuilder::new()
                .with_constraint("quent.ref-target.v0.1.0", Some(target.to_owned()))
                .with_constraint("quent.ref-tree.v0.1.0", None)
                .build()
                .unwrap(),
        }
    }
    quent_schema::test_utils::schema(
        "Tree",
        [
            entity("Root", [event("created", [])]),
            entity("OtherRoot", [event("created", [])]),
            entity(
                "Z::Branch",
                [event("created", [field("parent", parent("Root"))])],
            ),
            entity(
                "Branch",
                [
                    event("created", [field("parent", parent("Root"))]),
                    event_with(
                        "declared",
                        Cardinality::Multi,
                        [field("parent", parent("Root"))],
                    ),
                ],
            ),
            entity(
                "Leaf",
                [
                    event("created", [field("parent", parent("Branch"))]),
                    event("unrelated", [field("reference", reference("Branch", None))]),
                    event("declared", [field("parent", record_type("ParentRecord"))]),
                ],
            ),
        ],
        [record(
            "ParentRecord",
            [field(
                "type",
                DataType::Option(Box::new(DataType::List(Box::new(parent("Branch"))))),
            )],
        )],
    )
}
