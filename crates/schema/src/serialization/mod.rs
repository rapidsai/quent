// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Versioned schema document serialization.

use std::io::{self, Read, Write};

use std::{fmt, marker::PhantomData};

use semver::Version;
use serde::de::{DeserializeOwned, MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::value::RawValue;

use crate::Schema;

/// Writes a complete schema document stamped with the producing Quent release.
///
/// # Errors
///
/// Returns an error if writing fails. The destination may contain a partial document.
pub fn write(schema: &Schema, writer: impl Write) -> io::Result<()> {
    serde_json::to_writer(
        writer,
        &Document {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            schema,
        },
    )
    .map_err(Into::into)
}

/// Reads one complete schema document, preserving declaration order.
///
/// # Errors
///
/// Returns an error for read failures, unsupported versions, or invalid documents.
pub fn read(reader: impl Read) -> io::Result<Schema> {
    let document: Document<Box<RawValue>> = read_object(reader)?;
    let version = Version::parse(&document.version)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if (version.major, version.minor) != (0, 2) || !version.pre.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unsupported schema version {version}"),
        ));
    }
    read_object(document.schema.get().as_bytes())
}

#[derive(Serialize, Deserialize)]
struct Document<S> {
    version: String,
    schema: S,
}

// Serde structs also accept positional arrays. Versioned documents require named members.
fn read_object<T: DeserializeOwned>(reader: impl Read) -> io::Result<T> {
    struct Object<T>(PhantomData<T>);

    impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
        type Value = T;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a schema document object")
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }

    let mut decoder = serde_json::Deserializer::from_reader(reader);
    let value = decoder.deserialize_map(Object(PhantomData))?;
    decoder.end()?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::{read, write};
    use crate::builder::SchemaBuilder;
    use serde_json::{Value, json};

    const FIXTURE: &str = include_str!("schema.json");

    #[test]
    fn persisted_fixture_preserves_declarations_and_annotations() {
        let schema = read(FIXTURE.as_bytes()).unwrap();
        let entity = schema.entity(&"io::Stream".parse().unwrap()).unwrap();
        assert_eq!(
            entity
                .events()
                .map(|e| e.name().to_string())
                .collect::<Vec<_>>(),
            ["open", "append"]
        );
        assert_eq!(schema.annotations().docs(), Some("A λ stream"));
        assert_eq!(
            schema.annotations().metadata("absent").unwrap().data(),
            None
        );
        assert_eq!(
            schema.annotations().metadata("empty").unwrap().data(),
            Some("")
        );
        let mut output = Vec::new();
        write(&schema, &mut output).unwrap();
        assert!(
            std::str::from_utf8(&output)
                .unwrap()
                .starts_with("{\"version\":")
        );
        let mut expected: Value = serde_json::from_str(FIXTURE).unwrap();
        expected["version"] = json!(env!("CARGO_PKG_VERSION"));
        assert_eq!(serde_json::from_slice::<Value>(&output).unwrap(), expected);
    }

    #[test]
    fn minimal_document_is_independent_of_formatting_and_member_order() {
        let schema = SchemaBuilder::try_new("Demo").unwrap().build().unwrap();
        let input = br#"
        {
            "schema": {"entities": [], "records": [], "name": "Demo",
                       "annotations": {"docs":null,"metadata":{},"constraints":{}}},
            "version": "0.2.99"
        }
        "#;
        assert_eq!(read(input.as_slice()).unwrap(), schema);
    }

    #[test]
    fn invalid_documents_report_errors() {
        for s in [
            r#"["0.2.0",{"name":"Demo","entities":[],"records":[]}]"#,
            r#"{"version":"0.2.0","schema":["Demo",[],[]]}"#,
            r#"{"schema":{}}"#,
            r#"{"version":"0.2.0","version":"0.2.0","schema":{}}"#,
            r#"{"version":"0.2.0","schema":{},"schema":{}}"#,
            r#"{"version":"bad","schema":{}}"#,
        ] {
            assert!(read(s.as_bytes()).is_err());
        }
        assert!(read(format!("{FIXTURE} trailing").as_bytes()).is_err());
        for version in ["0.3.0", "0.2.0-alpha"] {
            let input = json!({"schema":false,"version":version}).to_string();
            assert!(
                read(input.as_bytes())
                    .unwrap_err()
                    .to_string()
                    .contains(&format!("unsupported schema version {version}"))
            );
        }
        assert!(
            read(
                FIXTURE
                    .replace("\"name\": \"label\"", "\"name\": \"1invalid\"")
                    .as_bytes()
            )
            .is_err()
        );
    }
}
