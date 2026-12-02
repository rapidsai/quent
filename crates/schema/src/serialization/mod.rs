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
pub fn write(schema: &Schema, writer: impl Write) -> Result<(), Error> {
    serde_json::to_writer(
        writer,
        &Document {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            schema,
        },
    )
    .map_err(Error::from_codec)
}

/// Reads one complete schema document, preserving declaration order.
///
/// # Errors
///
/// Returns [`Error::Io`] if the input stream fails, or
/// [`Error::InvalidDocument`] if the envelope or schema cannot be decoded.
/// A malformed version string yields [`Error::InvalidVersion`]. A valid
/// version outside the supported range yields [`Error::UnsupportedVersion`].
pub fn read(reader: impl Read) -> Result<Schema, Error> {
    let document: Document<Box<RawValue>> = read_object(reader)?;
    let version = Version::parse(&document.version).map_err(|source| Error::InvalidVersion {
        version: document.version,
        source,
    })?;
    if (version.major, version.minor) != (0, 2) || !version.pre.is_empty() {
        return Err(Error::UnsupportedVersion(version));
    }
    read_object(document.schema.get().as_bytes())
}

/// Errors returned by [`read`] and [`write`].
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("schema document I/O failed: {0}")]
    Io(#[source] io::Error),
    #[error("invalid schema document: {0}")]
    InvalidDocument(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("invalid schema version {version:?}: {source}")]
    InvalidVersion {
        version: String,
        source: semver::Error,
    },
    #[error("unsupported schema version {0}")]
    UnsupportedVersion(Version),
}

impl Error {
    fn from_codec(error: serde_json::Error) -> Self {
        if error.is_io() {
            Self::Io(error.into())
        } else {
            Self::InvalidDocument(Box::new(error))
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Document<S> {
    version: String,
    schema: S,
}

// Serde structs also accept positional arrays. Versioned documents require named members.
fn read_object<T: DeserializeOwned>(reader: impl Read) -> Result<T, Error> {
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
    let value = decoder
        .deserialize_map(Object(PhantomData))
        .map_err(Error::from_codec)?;
    decoder.end().map_err(Error::from_codec)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::{Error, read, write};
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
            r#"{"version":"0.2.0","schema": "#,
        ] {
            assert!(matches!(read(s.as_bytes()), Err(Error::InvalidDocument(_))));
        }
        assert!(read(format!("{FIXTURE} trailing").as_bytes()).is_err());
        assert!(
            matches!(read(br#"{"version":"bad","schema":{}}"#.as_slice()), Err(Error::InvalidVersion {version, ..}) if version == "bad")
        );
        for version in ["0.3.0", "0.2.0-alpha"] {
            let input = json!({"schema":false,"version":version}).to_string();
            assert!(
                matches!(read(input.as_bytes()), Err(Error::UnsupportedVersion(found)) if found == version.parse().unwrap())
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

    #[test]
    fn reports_stream_failure_as_io() {
        struct BrokenReader;

        impl std::io::Read for BrokenReader {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::TimedOut.into())
            }
        }

        assert!(
            matches!(read(BrokenReader), Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::TimedOut)
        );
    }

    #[test]
    fn write_preserves_io_error_kind() {
        let schema = SchemaBuilder::try_new("Demo").unwrap().build().unwrap();
        let error = write(&schema, &mut [][..]).unwrap_err();
        assert!(matches!(
            error, Error::Io(source) if source.kind() == std::io::ErrorKind::WriteZero
        ));
    }
}
