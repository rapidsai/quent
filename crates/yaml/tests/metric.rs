// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_instrumentation_build::{Options, generate_str};
use quent_metric::MetricDefinition;
use quent_schema::{
    Cardinality, DataType, Schema,
    test_utils::{ident, path},
};
use quent_yaml::{Error, Origin, parse_from_str};

const MODEL: &str = "
quent: '0.2.0'
model: queue_metrics
entities:
  Worker:
    events:
      started: {}
metrics:
  QueueDepth:
    doc: Queue depth.
    metadata:
      owner: platform
    type: u64
    unit: '{item}'
    attributes:
      - average_batch_size: f64
    events:
      initialized:
        attributes:
          - worker: { scope-ref: Worker }
    samples:
      enqueued:
        doc: Record a depth after enqueueing.
        metadata:
          source: enqueue
        attributes:
          - priority: u8
      dequeued:
        attributes:
          - context: dynamic
";

fn schema_of(source: &str) -> Schema {
    let parsed = parse_from_str(source, None).expect("valid YAML model");
    assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
    parsed.schema
}

fn assert_invalid(source: &str, expected: &str) {
    match parse_from_str(source, None) {
        Err(Error::Invalid(diagnostics)) => {
            let diagnostics = diagnostics.to_string();
            assert!(diagnostics.contains(expected), "{diagnostics}");
        }
        other => panic!("expected diagnostics, got {other:?}"),
    }
}

#[test]
fn lowers_stream_with_sample_attributes_and_scoped_initialization() {
    let schema = schema_of(MODEL);
    let stream = schema.entity(&path("QueueDepth")).unwrap();
    let definition = MetricDefinition::from_entity(stream).unwrap().unwrap();
    assert_eq!(definition.unit(), Some("{item}"));
    assert_eq!(
        definition.samples().collect::<Vec<_>>(),
        [&ident("dequeued"), &ident("enqueued")]
    );
    assert_eq!(stream.annotations().docs(), Some("Queue depth."));
    assert_eq!(
        stream.annotations().metadata("owner").unwrap().data(),
        Some("platform")
    );

    let initialized = stream.event(&ident("initialized")).unwrap();
    assert_eq!(initialized.cardinality(), Cardinality::Once);
    assert!(matches!(
        initialized
            .fields()
            .map(|field| field.ty())
            .collect::<Vec<_>>()
            .as_slice(),
        [DataType::EntityRef { .. }]
    ));

    for (name, attribute, attribute_type) in [
        ("enqueued", "priority", DataType::U8),
        ("dequeued", "context", DataType::DynamicRecord),
    ] {
        let event = stream.event(&ident(name)).unwrap();
        assert_eq!(event.cardinality(), Cardinality::Multi);
        assert_eq!(
            event
                .fields()
                .map(|field| (field.name(), field.ty()))
                .collect::<Vec<_>>(),
            [
                (&ident("value"), &DataType::U64),
                (&ident("average_batch_size"), &DataType::F64),
                (&ident(attribute), &attribute_type)
            ]
        );
    }
    let enqueued = stream.event(&ident("enqueued")).unwrap();
    assert_eq!(
        enqueued.annotations().docs(),
        Some("Record a depth after enqueueing.")
    );
    assert_eq!(
        enqueued.annotations().metadata("source").unwrap().data(),
        Some("enqueue")
    );
}

#[test]
fn generates_repeatable_sample_methods_with_value_first() {
    let source = generate_str(&schema_of(MODEL), &Options::default()).unwrap();
    for variant in ["Enqueued {", "Dequeued {"] {
        let (_, fields) = source.split_once(variant).expect("missing sample variant");
        let mut lines = fields.trim_start().lines().map(str::trim);
        let docs = lines.next().and_then(|line| line.strip_prefix("///"));
        assert_eq!(
            docs.map(str::trim),
            Some("Sample value measured in `{item}`."),
            "{variant}"
        );
        assert_eq!(lines.next(), Some("value: u64,"), "{variant}");
    }
    for (name, attribute) in [("enqueued", "priority: u8"), ("dequeued", "context:")] {
        let signature = source
            .split_once(&format!("pub fn {name}("))
            .unwrap_or_else(|| panic!("missing {name}:\n{source}"))
            .1
            .split_once(") ->")
            .unwrap()
            .0;
        let signature = signature.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            signature.starts_with(&format!(
                "&self, value: u64, average_batch_size: f64, {attribute}"
            )),
            "{signature}"
        );
    }
}

#[test]
fn rejects_invalid_stream_declarations() {
    let prefix = "quent: '0.2.0'\nmodel: m\nmetrics:\n  Metric:\n";
    for (declaration, expected) in [
        ("    samples: { sample: {} }\n", "missing field"),
        ("    type: u64\n", "missing field"),
        (
            "    type: u64\n    samples: {}\n",
            "must declare at least one sample event",
        ),
        (
            "    type: u64\n    samples: { sample: { multi: false } }\n",
            "unknown field",
        ),
        (
            "    type: u64\n    samples: { sample: {} }\n    interval: 1\n",
            "unknown field",
        ),
        (
            "    type: u64\n    samples: { sample: { attributes: [{ value: u64 }] } }\n",
            "duplicate name \"value\"",
        ),
        (
            "    type: u64\n    attributes: [{ value: u64 }]\n    samples: { sample: {} }\n",
            "common metric attribute `value` conflicts",
        ),
        (
            "    type: u64\n    attributes: [{ thread: string }]\n    samples: { sample: { attributes: [{ thread: string }] } }\n",
            "duplicate name \"thread\"",
        ),
        (
            "    type: u64\n    samples: { sample: {} }\n    events: { sample: {} }\n",
            "duplicate name \"sample\"",
        ),
    ] {
        assert_invalid(&format!("{prefix}{declaration}"), expected);
    }
}

#[test]
fn reports_invalid_sample_type_once_at_the_type_key() {
    for ty in ["string", "{ option: u64 }"] {
        let source = format!(
            "quent: '0.2.0'\nmodel: m\nmetrics:\n  Metric:\n    type: {ty}\n    samples: {{ first: {{}}, second: {{}} }}\n"
        );
        let Err(Error::Invalid(diagnostics)) = parse_from_str(source, None) else {
            panic!("expected invalid metric type {ty}");
        };
        assert_eq!(diagnostics.iter().count(), 1, "{diagnostics}");
        let diagnostic = diagnostics.iter().next().unwrap();
        assert_eq!(
            diagnostic.origin,
            Origin::Path("metrics.Metric.type".into())
        );
        assert!(
            diagnostic.message.contains("numeric scalar"),
            "{diagnostic}"
        );
    }
}

#[test]
fn reports_independent_metric_lowering_errors_in_one_parse() {
    let source = "
quent: '0.2.0'
model: m
metrics:
  Metric:
    type: u64
    constraints:
      quent.metric.v0.1.0: '{}'
    samples:
      bad-sample: {}
      later:
        attributes:
          - bad-attribute: u8
";

    let Err(Error::Invalid(diagnostics)) = parse_from_str(source, None) else {
        panic!("expected invalid metric declaration");
    };
    assert_eq!(diagnostics.iter().count(), 3, "{diagnostics}");
    for (path, message) in [
        ("metrics.Metric", "`metrics:` declaration"),
        ("metrics.Metric.samples.bad-sample", "invalid name"),
        (
            "metrics.Metric.samples.later.attributes.bad-attribute",
            "invalid name",
        ),
    ] {
        assert!(
            diagnostics.iter().any(|diagnostic| {
                matches!(&diagnostic.origin, Origin::Path(found) if found == path)
                    && diagnostic.message.contains(message)
            }),
            "{diagnostics}"
        );
    }
}

#[test]
fn rejects_duplicate_type_paths() {
    assert_invalid(
        "quent: '0.2.0'\nmodel: m\nentities:\n  Metric:\n    events: { started: {} }\n\
         metrics:\n  Metric:\n    type: u64\n    samples: { sample: {} }\n",
        "duplicate type path `Metric`",
    );
}

#[test]
fn directs_handwritten_annotations_to_metric_declarations() {
    assert_invalid(
        "quent: '0.2.0'\nmodel: m\nentities:\n  Metric:\n    events: { started: {} }\n    \
         constraints:\n      quent.metric.v0.1.0: '{}'\n",
        "`metrics:` declaration",
    );
}
