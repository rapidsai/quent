// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use serde_json::Value;
use wasm_bindgen::prelude::*;

const NAMESPACE_SEPARATOR: &str = "QuentNamespaceSeparator";

/// Parse YAML and return the validated schema as JSON.
///
/// Parser and validation diagnostics are returned as a rejected JavaScript value.
#[wasm_bindgen]
pub fn parse_schema_json(source: &str) -> Result<String, JsValue> {
    parse_schema_value(source)
        .and_then(|schema| serde_json::to_string(&schema).map_err(|error| error.to_string()))
        .map_err(|error| JsValue::from_str(&error))
}

fn parse_schema_value(source: &str) -> Result<Value, String> {
    let namespace_separator = collision_free_namespace_separator(source);
    let encoded_os_namespace = format!("quent{namespace_separator}os{namespace_separator}");
    let encoded = source
        .replace("::", &namespace_separator)
        .replace(&encoded_os_namespace, "quent::os::");
    let parsed = quent_yaml::parse_from_str(encoded, Some("editor.yaml"))
        .map_err(|error| error.to_string())?;
    let mut schema = serde_json::to_value(parsed.schema).map_err(|error| error.to_string())?;
    restore_namespaces(&mut schema, &namespace_separator);
    Ok(schema)
}

fn collision_free_namespace_separator(source: &str) -> String {
    let mut separator = NAMESPACE_SEPARATOR.to_owned();
    while source.contains(&separator) {
        separator.push('_');
    }
    separator
}

fn restore_namespaces(value: &mut Value, namespace_separator: &str) {
    match value {
        Value::Array(values) => values
            .iter_mut()
            .for_each(|value| restore_namespaces(value, namespace_separator)),
        Value::Object(values) => {
            let restored_path = values
                .get("name")
                .and_then(Value::as_str)
                .filter(|name| {
                    values.contains_key("namespace") && name.contains(namespace_separator)
                })
                .map(|name| {
                    let mut segments = name
                        .split(namespace_separator)
                        .map(str::to_owned)
                        .collect::<Vec<_>>();
                    let name = segments.pop().expect("a namespaced path has a name");
                    (segments, name)
                });
            if let Some((namespace, name)) = restored_path {
                values.insert("name".to_owned(), Value::String(name));
                values.insert(
                    "namespace".to_owned(),
                    Value::Array(namespace.into_iter().map(Value::String).collect()),
                );
            }
            values
                .values_mut()
                .for_each(|value| restore_namespaces(value, namespace_separator));
        }
        Value::String(value) => {
            *value = value.replace(namespace_separator, "::");
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_namespaced_declarations_and_references() {
        let schema = parse_schema_value(
            "\
quent: '0.1.0'
model: Namespaced
entities:
  Root::Parent:
    events:
      started: {}
  Child::Worker:
    events:
      started:
        attributes:
          parent: { scope-ref: Root::Parent }
",
        )
        .expect("schema parses");

        let paths = schema["entities"]
            .as_array()
            .expect("schema entities")
            .iter()
            .map(|entry| &entry["path"])
            .collect::<Vec<_>>();
        assert!(paths.contains(&&serde_json::json!({
            "namespace": ["Root"],
            "name": "Parent",
        })));
        assert!(paths.contains(&&serde_json::json!({
            "namespace": ["Child"],
            "name": "Worker",
        })));
        let json = schema.to_string();
        assert!(json.contains("Root::Parent"));
        assert!(!json.contains(NAMESPACE_SEPARATOR));
    }

    #[test]
    fn parses_os_types() {
        let schema = parse_schema_value(
            "\
quent: '0.1.0'
model: OsRecords
entities:
  Process:
    events:
      started:
        attributes:
          process: { os: process }
  Thread:
    events:
      started:
        attributes:
          thread: { os: thread }
          process: { scope-ref: Process }
",
        )
        .expect("schema parses");

        let paths = schema["records"]
            .as_array()
            .expect("schema records")
            .iter()
            .map(|entry| &entry["path"])
            .collect::<Vec<_>>();
        assert!(paths.contains(&&serde_json::json!({
            "namespace": ["quent", "os"],
            "name": "Process",
        })));
        assert!(paths.contains(&&serde_json::json!({
            "namespace": ["quent", "os"],
            "name": "Thread",
        })));
    }

    #[test]
    fn preserves_qualified_os_record_references() {
        let schema = parse_schema_value(
            "\
quent: '0.1.0'
model: OsRecords
entities:
  Process:
    events:
      started:
        attributes:
          process: quent::os::Process
  Thread:
    events:
      started:
        attributes:
          thread: quent::os::Thread
          process: { scope-ref: Process }
",
        )
        .expect("schema parses");

        let paths = schema["records"]
            .as_array()
            .expect("schema records")
            .iter()
            .map(|entry| &entry["path"])
            .collect::<Vec<_>>();
        assert!(paths.contains(&&serde_json::json!({
            "namespace": ["quent", "os"],
            "name": "Process",
        })));
        assert!(paths.contains(&&serde_json::json!({
            "namespace": ["quent", "os"],
            "name": "Thread",
        })));
    }

    #[test]
    fn preserves_literal_namespace_separator() {
        const LITERAL: &str = "literal-quentQuentNamespaceSeparatorosQuentNamespaceSeparator-value";
        let schema = parse_schema_value(&format!(
            "quent: '0.1.0'\nmodel: Literal\ndoc: {LITERAL}\nentities:\n  Item:\n    events:\n      created: {{}}\n"
        ))
        .expect("schema parses");

        assert_eq!(schema["annotations"]["docs"].as_str(), Some(LITERAL));
    }
}
