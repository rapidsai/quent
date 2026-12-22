// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_constraints::Constraint;
use quent_ref_target::{RefTargetConstraint, RefTargetError};
use quent_schema::{
    DataType, Schema,
    builder::{AnnotationsBuilder, SchemaBuilder},
    test_utils::{entity, event, field, ident, path, record, schema},
};

use crate::{Error, NameScope, Options, generate_str};

/// Checks that generation rejects schema references to entities that do not
/// exist.
#[test]
fn rejects_unknown_reference_targets_before_generating_code() {
    let annotations = AnnotationsBuilder::new()
        .with_constraint(RefTargetConstraint::NAME, Some("Missing".to_owned()))
        .build()
        .unwrap();
    let schema = schema(
        "Demo",
        [entity(
            "Task",
            [event(
                "created",
                [field(
                    "parent",
                    DataType::EntityRef {
                        data: None,
                        annotations,
                    },
                )],
            )],
        )],
        [],
    );

    assert!(matches!(
        generate_str(&schema, &Options::default(), &runtime()),
        Err(Error::InvalidRefTarget(
            RefTargetError::UnknownTarget { .. }
        ))
    ));
}

/// Checks that generation rejects distinct schema names that generate the same
/// Rust identifier.
#[test]
fn rejects_names_that_generate_the_same_rust_identifier() {
    let combined = Options {
        combined_event: true,
        ..Options::default()
    };
    let cases: [(Schema, Options, NameScope, &str, &str, &str); 8] = [
        (
            schema(
                "Demo",
                [entity(
                    "Task",
                    [event(
                        "started",
                        [field("byte", DataType::U8), field("Byte", DataType::U8)],
                    )],
                )],
                [],
            ),
            Options::default(),
            NameScope::EventFields {
                entity: path("Task"),
                event: ident("started"),
            },
            "field `byte`",
            "field `Byte`",
            "byte",
        ),
        (
            schema(
                "Demo",
                [entity(
                    "Task",
                    [event(
                        "started",
                        [field("self", DataType::U8), field("self_", DataType::U8)],
                    )],
                )],
                [],
            ),
            Options::default(),
            NameScope::EventFields {
                entity: path("Task"),
                event: ident("started"),
            },
            "field `self`",
            "field `self_`",
            "self_",
        ),
        (
            schema(
                "Demo",
                [entity(
                    "Task",
                    [event("was_paused", []), event("wasPaused", [])],
                )],
                [],
            ),
            Options::default(),
            NameScope::Events {
                entity: path("Task"),
            },
            "event `was_paused`",
            "event `wasPaused`",
            "WasPaused",
        ),
        (
            schema(
                "Demo",
                [],
                [record(
                    "Meta::Info",
                    [
                        field("fooBar", DataType::U8),
                        field("foo_bar", DataType::U8),
                    ],
                )],
            ),
            Options::default(),
            NameScope::RecordFields {
                record: path("Meta::Info"),
            },
            "field `fooBar`",
            "field `foo_bar`",
            "foo_bar",
        ),
        (
            schema(
                "Demo",
                [entity("Meta::task", [event("started", [])])],
                [record("Meta::Task", [])],
            ),
            Options::default(),
            NameScope::Types {
                namespace: vec![ident("Meta")],
            },
            "record `Task`",
            "entity `task`",
            "Task",
        ),
        (
            schema(
                "job_trace",
                [entity("JobTrace", [event("started", [])])],
                [],
            ),
            Options::default(),
            NameScope::Types { namespace: vec![] },
            "model `job_trace`",
            "entity `JobTrace`",
            "JobTrace",
        ),
        (
            schema(
                "Demo",
                [
                    entity("Foo::Task", [event("started", [])]),
                    entity("foo::Worker", [event("started", [])]),
                ],
                [],
            ),
            Options::default(),
            NameScope::Modules { namespace: vec![] },
            "namespace `Foo`",
            "namespace `foo`",
            "foo",
        ),
        (
            schema(
                "Demo",
                [
                    entity("A1::Left", [event("started", [])]),
                    entity("A_1::Right", [event("started", [])]),
                ],
                [],
            ),
            combined,
            NameScope::CombinedEventVariants { namespace: vec![] },
            "namespace `A1`",
            "namespace `A_1`",
            "A1",
        ),
    ];

    for (schema, opts, expected_scope, expected_first, expected_second, expected_generated) in cases
    {
        match generate_str(&schema, &opts, &runtime()) {
            Err(Error::NameCollision {
                scope,
                first,
                second,
                generated,
            }) => {
                assert_eq!(*scope, expected_scope);
                assert_eq!(first.to_string(), expected_first);
                assert_eq!(second.to_string(), expected_second);
                assert_eq!(generated, expected_generated);
            }
            other => panic!("expected a name collision, got {other:?}"),
        }
    }
}

#[test]
fn rejects_combined_event_enum_name_collision() {
    let colliding = schema(
        "Demo",
        [entity("FooBar::FooBar", [event("created", [])])],
        [],
    );
    let renamed = schema("Demo", [entity("FooBar::Task", [event("created", [])])], []);
    let combined = Options {
        combined_event: true,
        ..Options::default()
    };

    match generate_str(&colliding, &combined, &runtime()) {
        Err(Error::NameCollision {
            scope,
            first,
            second,
            generated,
        }) => {
            assert_eq!(
                *scope,
                NameScope::Types {
                    namespace: vec![ident("FooBar")]
                }
            );
            assert_eq!(first.to_string(), "entity `FooBar`");
            assert_eq!(second.to_string(), "namespace `FooBar`");
            assert_eq!(generated, "FooBarEvent");
        }
        Ok(source) => panic!(
            "expected a name collision, generated {} FooBarEvent enums",
            source.matches("pub enum FooBarEvent").count()
        ),
        Err(error) => panic!("expected a name collision, got {error:?}"),
    }
    assert!(generate_str(&renamed, &combined, &runtime()).is_ok());
    assert!(generate_str(&colliding, &Options::default(), &runtime()).is_ok());
}

#[test]
fn rejects_generated_event_enum_type_collisions() {
    let combined = Options {
        combined_event: true,
        ..Options::default()
    };
    let cases: [(Schema, Options, NameScope, &str, &str, &str); 5] = [
        (
            schema(
                "Demo",
                [entity("Task", [event("started", [])])],
                [record("TaskEvent", [])],
            ),
            Options::default(),
            NameScope::Types { namespace: vec![] },
            "record `TaskEvent`",
            "entity `Task`",
            "TaskEvent",
        ),
        (
            schema(
                "Demo",
                [
                    entity("Task", [event("started", [])]),
                    entity("TaskEvent", [event("started", [])]),
                ],
                [],
            ),
            Options::default(),
            NameScope::Types { namespace: vec![] },
            "entity `TaskEvent`",
            "entity `Task`",
            "TaskEvent",
        ),
        (
            schema("TaskEvent", [entity("Task", [event("started", [])])], []),
            Options::default(),
            NameScope::Types { namespace: vec![] },
            "model `TaskEvent`",
            "entity `Task`",
            "TaskEvent",
        ),
        (
            schema("Demo", [], [record("DemoEvent", [])]),
            Options {
                combined_event: true,
                ..Options::default()
            },
            NameScope::Types { namespace: vec![] },
            "record `DemoEvent`",
            "model `Demo`",
            "DemoEvent",
        ),
        (
            schema(
                "Demo",
                [entity("Foo::FooEvent", [event("started", [])])],
                [],
            ),
            combined,
            NameScope::Types {
                namespace: vec![ident("Foo")],
            },
            "entity `FooEvent`",
            "namespace `Foo`",
            "FooEvent",
        ),
    ];

    for (schema, opts, expected_scope, expected_first, expected_second, expected_generated) in cases
    {
        match generate_str(&schema, &opts, &runtime()) {
            Err(Error::NameCollision {
                scope,
                first,
                second,
                generated,
            }) => {
                assert_eq!(*scope, expected_scope);
                assert_eq!(first.to_string(), expected_first);
                assert_eq!(second.to_string(), expected_second);
                assert_eq!(generated, expected_generated);
            }
            other => panic!("expected a name collision for {expected_generated}, got {other:?}"),
        }
    }

    // Without combined_event, DemoEvent is not generated for the model.
    let no_combined = schema("Demo", [], [record("DemoEvent", [])]);
    assert!(generate_str(&no_combined, &Options::default(), &runtime()).is_ok());
}

pub(crate) fn runtime() -> crate::Runtime {
    crate::Runtime {
        events: syn::parse_quote!(::quent_events),
        build_info: syn::parse_quote!(::quent_build_info),
        entity_marker: syn::parse_quote!(::quent_events::EntityMarker),
        serde: None,
    }
}

#[test]
fn built_in_derive_path_spellings_are_deduplicated() {
    let schema = SchemaBuilder::try_new("Demo")
        .unwrap()
        .with_record(record("Meta", []))
        .with_entity(entity("Query", [event("created", [])]))
        .build()
        .unwrap();
    let opts = Options {
        debug: true,
        serde: true,
        event_derives: &[
            "Debug",
            "std::fmt::Debug",
            "::core::fmt::Debug",
            "serde::Serialize",
            "::serde::Serialize",
        ],
        record_derives: &[
            "Debug",
            "core::fmt::Debug",
            "::std::fmt::Debug",
            "serde::Deserialize",
            "::serde::Deserialize",
        ],
        ..Options::default()
    };

    let source = generate_str(&schema, &opts, &runtime()).unwrap();

    let derives = "#[derive(Debug, ::serde::Serialize, ::serde::Deserialize)]";
    assert_eq!(source.matches(derives).count(), 2);
}
