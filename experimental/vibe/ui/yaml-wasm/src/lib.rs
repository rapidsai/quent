// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_schema::Schema;
use wasm_bindgen::prelude::*;

/// Parse YAML and return the validated schema as JSON.
///
/// Parser and validation diagnostics are returned as a rejected JavaScript value.
#[wasm_bindgen]
pub fn parse_schema_json(source: &str) -> Result<String, JsValue> {
    parse_schema(source)
        .and_then(|schema| serde_json::to_string(&schema).map_err(|error| error.to_string()))
        .map_err(|error| JsValue::from_str(&error))
}

fn parse_schema(source: &str) -> Result<Schema, String> {
    quent_yaml::parse_from_str(source, Some("editor.yaml"))
        .map(|parsed| parsed.schema)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_qualified_declarations() {
        for declaration in [
            "records: { 'Root::Data': {} }",
            "entities: { 'Root::Worker': { events: { started: {} } } }",
        ] {
            let source = format!("quent: '0.2.0'\nmodel: Namespaced\n{declaration}\n");
            let error = parse_schema(&source).unwrap_err();
            assert!(error.contains("invalid name"), "{error}");
        }
    }

    #[test]
    fn parses_os_types() {
        let schema = parse_schema(
            "\
quent: '0.2.0'
model: OsRecords
entities:
  Process:
    events:
      started:
        attributes:
          - process: { os: process }
  Thread:
    events:
      started:
        attributes:
          - thread: { os: thread }
          - process: { scope-ref: Process }
",
        )
        .expect("schema parses");

        for name in ["quent::os::Process", "quent::os::Thread"] {
            assert!(schema.record(&name.parse().unwrap()).is_some(), "{name}");
        }
    }

    #[test]
    fn preserves_qualified_os_record_references() {
        let schema = parse_schema(
            "\
quent: '0.2.0'
model: OsRecords
entities:
  Process:
    events:
      started:
        attributes:
          - process: quent::os::Process
  Thread:
    events:
      started:
        attributes:
          - thread: quent::os::Thread
          - process: { scope-ref: Process }
",
        )
        .expect("schema parses");

        for name in ["quent::os::Process", "quent::os::Thread"] {
            assert!(schema.record(&name.parse().unwrap()).is_some(), "{name}");
        }
    }
}
