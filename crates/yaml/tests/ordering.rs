// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_instrumentation_build::{Options, generate_str};
use quent_schema::{Schema, test_utils::path};
use quent_yaml::{Error, Origin, parse_from_str};

const MODEL: &str = "
quent: '0.2.0'
model: Ordering
constraints: { example.z: z, example.a: a }
metadata: { z: z, a: null }
records: { Z: {}, A: { fields: [{ z: u64 }, { a: string }] } }
entities:
  Worker:
    events: { z: {}, a: { attributes: [{ z: u64 }, { a: string }] } }
  Agent:
    events: { started: {} }
fsms:
  Job:
    states: { queued: { initial: true, to: [done], attributes: [{ z: u64 }, { a: string }] }, done: {} }
logs:
  Log:
    events: { z: {}, a: {} }
    levels: [{ name: warn }, { name: debug, attributes: [{ z: u64 }, { a: string }] }]
metrics:
  Metric:
    type: u64
    samples: { z: {}, a: { attributes: [{ z: u64 }, { a: string }] } }
";

fn schema_of(source: &str) -> Schema {
    parse_from_str(source, None)
        .expect("valid YAML model")
        .schema
}

#[test]
fn reordering_named_declarations_and_constraints_preserves_the_schema() {
    let reordered = MODEL
        .replace("  Agent:\n    events: { started: {} }\n", "")
        .replace("entities:\n", "entities:\n  Agent:\n    events: { started: {} }\n")
        .replace("example.z: z, example.a: a", "example.a: a, example.z: z")
        .replace(
            "Z: {}, A: { fields: [{ z: u64 }, { a: string }] }",
            "A: { fields: [{ z: u64 }, { a: string }] }, Z: {}",
        )
        .replace(
            "z: {}, a: { attributes: [{ z: u64 }, { a: string }] }",
            "a: { attributes: [{ z: u64 }, { a: string }] }, z: {}",
        )
        .replace("z: {}, a: {}", "a: {}, z: {}")
        .replace(
            "queued: { initial: true, to: [done], attributes: [{ z: u64 }, { a: string }] }, done: {}",
            "done: {}, queued: { initial: true, to: [done], attributes: [{ z: u64 }, { a: string }] }",
        );
    let schema = schema_of(MODEL);
    assert_eq!(schema, schema_of(&reordered));
    assert_eq!(
        schema
            .entity(&path("Worker"))
            .unwrap()
            .events()
            .map(|event| event.name().to_string())
            .collect::<Vec<_>>(),
        ["a", "z"]
    );
}

#[test]
fn log_levels_follow_sequence_order() {
    let schema = schema_of(MODEL);
    assert_eq!(
        schema
            .entity(&path("Log"))
            .unwrap()
            .events()
            .map(|event| event.name().to_string())
            .collect::<Vec<_>>(),
        ["a", "z", "warn", "debug"]
    );
}

#[test]
fn generated_event_parameters_follow_yaml_attribute_order() {
    let source = "
quent: '0.2.0'
model: Ordering
entities:
  Worker:
    events:
      started:
        attributes:
          - enabled: bool
          - attempt: u32
";
    let generated = generate_str(&schema_of(source), &Options::default()).unwrap();
    let signature = generated
        .split_once("pub fn started(")
        .unwrap()
        .1
        .split_once(") ->")
        .unwrap()
        .0;
    let signature = signature.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        signature.trim_end_matches(','),
        "&mut self, enabled: bool, attempt: u32"
    );
}

#[test]
fn record_fields_follow_sequence_order() {
    let schema = schema_of(MODEL);
    let record = schema.record(&path("A")).unwrap();
    assert_eq!(
        record
            .fields()
            .map(|field| field.name().to_string())
            .collect::<Vec<_>>(),
        ["z", "a"]
    );
}

#[test]
fn metadata_follows_key_order() {
    let schema = schema_of(MODEL);
    let metadata = schema
        .annotations()
        .metadata_entries()
        .map(|entry| (entry.name(), entry.data()))
        .collect::<Vec<_>>();
    assert_eq!(metadata, [("a", None), ("z", Some("z"))]);

    let reordered = MODEL.replace("metadata: { z: z, a: null }", "metadata: { a: null, z: z }");
    assert_eq!(schema, schema_of(&reordered));
}

#[test]
fn metadata_rejects_keys_that_convert_to_the_same_string() {
    let source = "quent: '0.2.0'\nmodel: Ordering\n";
    let schema = schema_of(&format!("{source}metadata: {{ 0: a }}\n"));
    let entry = schema.annotations().metadata_entries().next().unwrap();
    assert_eq!((entry.name(), entry.data()), ("0", Some("a")));

    for metadata in ["  0: a\n  '0': b", "  '0': b\n  0: a"] {
        let error = parse_from_str(format!("{source}metadata:\n{metadata}\n"), None).unwrap_err();
        let Error::Invalid(diagnostics) = error else {
            panic!("expected parse diagnostics, got {error}");
        };
        let diagnostic = diagnostics.iter().next().unwrap();
        assert_eq!(diagnostic.message, "duplicate mapping key \"0\"");
        assert_eq!(diagnostic.origin, Origin::Location { line: 5, column: 3 });
    }
}

#[test]
fn declaration_maps_reject_keys_that_convert_to_the_same_string() {
    let source = "quent: '0.2.0'\nmodel: Ordering\n";
    for (declaration, key) in [
        ("constraints: {0: a, '0': b}", "0"),
        ("constraints: {'0': b, 0: a}", "0"),
        (
            "entities: {!!binary V29ya2Vy: {events: {first: {}}}, Worker: {events: {second: {}}}}",
            "Worker",
        ),
        (
            "entities: {Worker: {events: {second: {}}}, !!binary V29ya2Vy: {events: {first: {}}}}",
            "Worker",
        ),
    ] {
        let error = parse_from_str(format!("{source}{declaration}\n"), None)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!("duplicate mapping key {key:?}")),
            "{error}"
        );
    }
}

#[test]
fn fields_and_attributes_require_sequences() {
    for declarations in [
        "records: { Result: { fields: { count: u64 } } }",
        "entities: { Worker: { events: { started: { attributes: { count: u64 } } } } }",
    ] {
        let source = format!("quent: '0.2.0'\nmodel: Ordering\n{declarations}\n");
        assert!(parse_from_str(source, None).is_err(), "{declarations}");
    }
}

#[test]
fn field_entries_require_exactly_one_key() {
    for fields in ["[{}]", "[[count, u64]]"] {
        let source = format!(
            "quent: '0.2.0'\nmodel: Ordering\nrecords: {{ Result: {{ fields: {fields} }} }}\n"
        );
        assert!(parse_from_str(source, None).is_err(), "{fields}");
    }
}

#[test]
fn field_entry_with_multiple_keys_names_the_keys() {
    let source = "
quent: '0.2.0'
model: Ordering
records:
  Result:
    fields:
      - { count: u64, doc: text }
";
    let error = parse_from_str(source, None).unwrap_err().to_string();
    assert!(
        error.contains(
            "expected a mapping with exactly one entry, found multiple keys including \"count\" and \"doc\""
        ),
        "{error}"
    );
}

#[test]
fn field_entry_with_missing_value_checks_for_misindented_keys() {
    let source = "
quent: '0.2.0'
model: Ordering
records:
  Result:
    fields:
";
    for (fields, expected) in [
        (
            "      - a:\n        type: u8\n",
            "found multiple keys including \"a\" and \"type\"",
        ),
        ("      - a:\n", "missing value for key \"a\""),
    ] {
        let error = parse_from_str(format!("{source}{fields}"), None)
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn duplicate_field_names_in_a_sequence_are_rejected() {
    let source = "
quent: '0.2.0'
model: Ordering
records:
  Result:
    fields:
      - count: u64
      - count: u32
";
    let error = parse_from_str(source, None).unwrap_err();
    assert!(
        error.to_string().contains("duplicate name \"count\""),
        "{error}"
    );
}

#[test]
fn duplicate_event_attribute_names_in_a_sequence_are_rejected() {
    let source = "
quent: '0.2.0'
model: Ordering
entities:
  Worker:
    events:
      started:
        attributes:
          - count: u64
          - count: u32
      ended: {}
";
    let error = parse_from_str(source, None).unwrap_err().to_string();
    assert!(error.contains("duplicate name \"count\""), "{error}");
}
