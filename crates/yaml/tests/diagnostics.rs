// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Diagnostics tests: every rejection carries a useful message.

use quent_yaml::{Error, Origin, parse_from_str};

const HEADER: &str = "\
quent: '0.2.0'
model: m
";

/// Parse `src`, expect failure, and assert one diagnostic contains all
/// `needles` (checked against message and help).
#[track_caller]
fn expect_raw(src: &str, needles: &[&str]) {
    let diagnostics = match parse_from_str(src, None) {
        Err(Error::Invalid(d)) => d,
        Err(e) => panic!("expected diagnostics, got {e:?}"),
        Ok(_) => panic!("expected failure, parsed fine:\n{src}"),
    };
    let matched = diagnostics.iter().any(|d| {
        needles.iter().all(|needle| {
            d.message.contains(needle) || d.help.as_deref().is_some_and(|h| h.contains(needle))
        })
    });
    assert!(
        matched,
        "no diagnostic containing {needles:?}; got:\n{diagnostics}"
    );
}

/// Like [`expect_raw`], prefixing the standard `quent: '0.2.0'` / `model: m` header
/// so a test spells out only the body under scrutiny.
#[track_caller]
fn expect_error(body: &str, needles: &[&str]) {
    expect_raw(&format!("{HEADER}{body}"), needles);
}

#[test]
fn bad_format_version() {
    expect_raw(
        "\
quent: beta
model: m
",
        &["unsupported Quent version `beta`"],
    );
}

#[test]
fn compatible_versions() {
    for version in ["0.2", "0.2.0", "0.2.1"] {
        let source = format!("quent: '{version}'\nmodel: m\n");
        assert!(parse_from_str(&source, None).is_ok(), "{version}");
    }
}

#[test]
fn unsupported_version() {
    for version in ["alpha", "0.1.0", "0.3.0"] {
        expect_raw(
            &format!("quent: '{version}'\nmodel: m\n"),
            &[
                &format!("unsupported Quent version `{version}`"),
                ">=0.2, <0.3",
            ],
        );
    }
}

#[test]
fn metadata_preserves_non_finite_scalar_as_text() {
    let parsed = parse_from_str(format!("{HEADER}metadata: {{ sentinel: .nan }}\n"), None)
        .expect("metadata parses as text");
    let annotations = parsed.schema.annotations();
    let entry = annotations.metadata_entries().next().unwrap();
    assert_eq!((entry.name(), entry.data()), ("sentinel", Some(".nan")));
}

#[test]
fn rejects_unsupported_version_before_decoding_legacy_attributes() {
    expect_raw(
        "\
model: m
metadata: { sentinel: .nan }
entities:
  Worker:
    events:
      started:
        attributes: { count: u32 }
quent: '0.1.0'
",
        &["unsupported Quent version `0.1.0`", ">=0.2, <0.3"],
    );
}

#[test]
fn event_multi_must_be_boolean() {
    expect_error(
        "\
entities:
  E:
    events:
      started:
        multi: sometimes
",
        &["invalid boolean"],
    );
}

#[test]
fn malformed_type_name() {
    // A compact Rust-style spelling is just an unusable bare type name.
    expect_error(
        "\
records:
  R:
    fields:
      - f: Vec<u8>
",
        &["invalid type `Vec<u8>`"],
    );
}

#[test]
fn invalid_and_reserved_names() {
    expect_error(
        "\
records:
  'has space':
    fields: [{ x: u8 }]
",
        &["invalid name `has space`"],
    );
    expect_error(
        "\
records:
  string:
    fields: [{ x: u8 }]
",
        &["`string` is a reserved type name"],
    );
}

#[test]
fn unknown_record_reference() {
    expect_error(
        "\
records:
  R:
    fields:
      - f: Ghost
",
        &["unresolved reference"],
    );
}

#[test]
fn recursive_record() {
    expect_error(
        "\
records:
  Node:
    fields:
      - next: { option: Node }
",
        &["record `Node` is recursive"],
    );
}

#[test]
fn entity_without_events() {
    expect_error(
        "\
entities:
  E:
    events: {}
",
        &["entity `E` declares no events"],
    );
}

#[test]
fn invalid_sibling_names_do_not_panic() {
    // Two records with invalid names must both surface as diagnostics rather
    // than reaching the builder as a shared placeholder and panicking.
    expect_error(
        "\
records:
  'a b':
    fields: [{ x: u8 }]
  'c d':
    fields: [{ x: u8 }]
",
        &["invalid name `a b`"],
    );
}

#[test]
fn empty_annotation_name() {
    expect_error(
        "\
constraints:
  '': x
",
        &["name must not be empty"],
    );
}

#[test]
fn syntax_error_has_a_location() {
    let Err(Error::Invalid(diagnostics)) = parse_from_str(
        "\
quent: '0.2.0'
model: [
",
        None,
    ) else {
        panic!("expected failure");
    };
    assert!(
        diagnostics
            .iter()
            .any(|d| matches!(d.origin, Origin::Location { .. })),
        "parse errors should carry a location: {diagnostics}"
    );
}
