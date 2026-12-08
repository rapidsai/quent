// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_constraints::validate;
use quent_metric::{
    MetricConstraint, MetricDefinition, MetricDefinitionError, MetricEntityBuilder,
    MetricEntityBuilderError, MetricError, SampleDecl,
};
use quent_schema::{
    Annotations, Cardinality, DataType, Entity, Event, Field,
    builder::{AnnotationsBuilder, EntityBuilder, EventBuilder, SchemaBuilder},
    test_utils::{field, ident, path},
};

fn annotations(data: Option<&str>) -> Annotations {
    AnnotationsBuilder::new()
        .with_constraint(MetricDefinition::NAME, data.map(str::to_owned))
        .build()
        .unwrap()
}

fn event(name: &str, cardinality: Cardinality, fields: impl IntoIterator<Item = Field>) -> Event {
    EventBuilder::new(ident(name), cardinality)
        .with_fields(fields)
        .build()
        .unwrap()
}

fn sample(name: &str, ty: DataType) -> Event {
    event(name, Cardinality::Multi, [field("value", ty)])
}

fn entity(events: impl IntoIterator<Item = Event>, annotations: Annotations) -> Entity {
    EntityBuilder::new(path("QueueDepth"))
        .with_events(events)
        .with_annotations(annotations)
        .build()
        .unwrap()
}

fn check(entity: Entity) -> Result<(), MetricError> {
    let schema = SchemaBuilder::new(ident("QueueMetrics"))
        .with_entity(entity)
        .build()
        .unwrap();
    let report = validate::<(MetricConstraint,)>(&schema);
    report.base_constraints.unwrap();
    assert!(report.unregistered_constraints.is_empty());
    report.results.0
}

#[test]
fn builder_generates_repeatable_samples_alongside_ordinary_events() {
    let stream = MetricEntityBuilder::new(path("QueueDepth"), DataType::U64)
        .with_unit("{item}")
        .with_event(event("initialized", Cardinality::Once, []))
        .with_samples([
            SampleDecl {
                name: ident("enqueued"),
                annotations: Annotations::default(),
                attributes: vec![field("priority", DataType::U8)],
            },
            SampleDecl {
                name: ident("dequeued"),
                annotations: Annotations::default(),
                attributes: vec![field("context", DataType::DynamicRecord)],
            },
        ])
        .build()
        .unwrap();
    let definition = MetricDefinition::from_entity(&stream).unwrap().unwrap();
    assert_eq!(definition.unit(), Some("{item}"));
    let initialized = stream.event(&ident("initialized")).unwrap();
    assert_eq!(initialized.cardinality(), Cardinality::Once);
    assert_eq!(initialized.fields().count(), 0);
    for (name, attribute) in [("enqueued", "priority"), ("dequeued", "context")] {
        let event = stream.event(&ident(name)).unwrap();
        assert_eq!(event.cardinality(), Cardinality::Multi);
        assert_eq!(
            event.fields().map(|field| field.name()).collect::<Vec<_>>(),
            [&ident("value"), &ident(attribute)]
        );
        assert_eq!(event.field(&ident("value")).unwrap().ty(), &DataType::U64);
    }
    check(stream).unwrap();
}

#[test]
fn builder_rejects_repeated_shared_attributes() {
    let error = MetricEntityBuilder::new(path("QueueDepth"), DataType::U64)
        .with_attributes([field("thread", DataType::String)])
        .with_attributes([field("thread", DataType::String)])
        .with_sample(SampleDecl {
            name: ident("sample"),
            annotations: Annotations::default(),
            attributes: vec![],
        })
        .build()
        .unwrap_err();
    assert!(matches!(
        error,
        MetricEntityBuilderError::CommonAttributeCollision { name } if name == "thread"
    ));
}

#[test]
fn samples_share_one_value_type_and_can_have_different_attributes() {
    let definition = MetricDefinition::new(
        [ident("enqueued"), ident("dequeued")],
        Some(" {item} ".to_owned()),
    )
    .unwrap();
    let data = definition.constraint_data().unwrap();
    let stream = entity(
        [
            event("initialized", Cardinality::Once, []),
            event(
                "enqueued",
                Cardinality::Multi,
                [
                    field("value", DataType::U64),
                    field("priority", DataType::U8),
                ],
            ),
            event(
                "dequeued",
                Cardinality::Multi,
                [
                    field("value", DataType::U64),
                    field("context", DataType::DynamicRecord),
                ],
            ),
        ],
        annotations(Some(&data)),
    );

    let decoded = MetricDefinition::from_entity(&stream).unwrap().unwrap();
    assert_eq!(decoded, definition);
    assert_eq!(decoded.samples().count(), 2);
    assert_eq!(decoded.unit(), Some(" {item} "));
    check(stream).unwrap();
}

#[test]
fn accepts_numeric_scalar_types_and_unspecified_units() {
    for ty in [
        DataType::U8,
        DataType::U16,
        DataType::U32,
        DataType::U64,
        DataType::I8,
        DataType::I16,
        DataType::I32,
        DataType::I64,
        DataType::F32,
        DataType::F64,
    ] {
        for data in [
            r#"{"samples":["sample"]}"#,
            r#"{"samples":["sample"],"unit":null}"#,
        ] {
            let stream = entity([sample("sample", ty.clone())], annotations(Some(data)));
            let definition = MetricDefinition::from_entity(&stream).unwrap().unwrap();
            assert_eq!(definition.unit(), None);
            assert_eq!(definition.samples().count(), 1);
            check(stream).unwrap();
        }
    }
}

#[test]
fn ignores_unannotated_entities() {
    let ordinary = entity(
        [event("initialized", Cardinality::Once, [])],
        Annotations::default(),
    );
    assert!(MetricDefinition::from_entity(&ordinary).is_none());
    check(ordinary).unwrap();
}

#[test]
fn rejects_annotations_on_events() {
    let misplaced = EventBuilder::new(ident("sample"), Cardinality::Multi)
        .with_annotations(annotations(Some(r#"{"samples":["sample"]}"#)))
        .build()
        .unwrap();
    let error = check(entity([misplaced], Annotations::default())).unwrap_err();
    assert!(matches!(error, MetricError::Misplaced { .. }), "{error}");
}

#[test]
fn rejects_invalid_definition_data() {
    for data in [
        None,
        Some("{"),
        Some(r#"[["sample"],null]"#),
        Some(r#"{"samples":["sample"],"extra":true}"#),
        Some(r#"{"samples":["sample"],"samples":["sample"]}"#),
        Some(r#"{"samples":["sample"],"unit":null,"unit":"ms"}"#),
        Some(r#"{"unit":"ms"}"#),
        Some(r#"{"samples":"sample"}"#),
        Some(r#"{"samples":[1]}"#),
        Some(r#"{"samples":["not-valid"]}"#),
        Some(r#"{"samples":[]}"#),
        Some(r#"{"samples":["sample"],"unit":5}"#),
    ] {
        let error =
            check(entity([sample("sample", DataType::U64)], annotations(data))).unwrap_err();
        assert!(
            matches!(error, MetricError::InvalidData { .. }),
            "{data:?}: {error}"
        );
    }
    assert!(matches!(
        MetricDefinition::new([], None),
        Err(MetricDefinitionError::EmptySamples)
    ));
}

#[test]
fn rejects_repeated_sample_names_in_definitions_and_annotations() {
    let error = MetricDefinition::new([ident("sample"), ident("sample")], None).unwrap_err();
    assert!(matches!(error, MetricDefinitionError::DuplicateSample { name } if name == "sample"));

    let error = check(entity(
        [sample("sample", DataType::U64)],
        annotations(Some(r#"{"samples":["sample","sample"]}"#)),
    ))
    .unwrap_err();
    assert!(matches!(
        error,
        MetricError::InvalidData {
            source: MetricDefinitionError::DuplicateSample { name },
            ..
        } if name == "sample"
    ));
}

#[test]
fn reports_missing_sample_event() {
    let error = check(entity(
        [sample("sample", DataType::U64)],
        annotations(Some(r#"{"samples":["absent"]}"#)),
    ))
    .unwrap_err();
    assert!(matches!(error, MetricError::MissingSample { event, .. } if event == "absent"));
}

#[test]
fn reports_wrong_cardinality_and_missing_value() {
    let error = check(entity(
        [event("sample", Cardinality::Once, [])],
        annotations(Some(r#"{"samples":["sample"]}"#)),
    ))
    .unwrap_err();
    assert!(matches!(
        error,
        MetricError::Multiple(errors)
            if matches!(
                errors.as_slice(),
                [MetricError::CardinalityMismatch { .. }, MetricError::MissingValue { .. }]
            )
    ));
}

#[test]
fn requires_a_numeric_scalar_value() {
    for ty in [
        DataType::Bool,
        DataType::String,
        DataType::Option(Box::new(DataType::U64)),
        DataType::List(Box::new(DataType::U64)),
        DataType::DynamicRecord,
    ] {
        let error = check(entity(
            [sample("sample", ty.clone())],
            annotations(Some(r#"{"samples":["sample"]}"#)),
        ))
        .unwrap_err();
        assert!(matches!(error, MetricError::NonnumericValue { found, .. } if *found == ty));
    }
}

#[test]
fn requires_one_value_type_across_samples() {
    let error = check(entity(
        [
            sample("first", DataType::U64),
            sample("second", DataType::I64),
        ],
        annotations(Some(r#"{"samples":["first","second"]}"#)),
    ))
    .unwrap_err();
    assert!(matches!(
        error,
        MetricError::InconsistentValueType {
            expected,
            found,
            ..
        } if *expected == DataType::U64 && *found == DataType::I64
    ));
}
