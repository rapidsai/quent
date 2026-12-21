// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Parses a YAML model file into a [`Schema`].
//!
//! [`parse_from_file`] takes a path, [`parse_from_str`] a string; both return
//! the schema plus any warnings, or the diagnostics explaining why it could not
//! be parsed.

use std::path::Path;

use quent_schema::Schema;
use serde::Deserialize;
use serde_saphyr::{MessageFormatter, NonFiniteFloatPolicy, Options, UserMessageFormatter};

mod ast;
mod diag;
mod extensions;
mod lower;
mod version;

pub use diag::{Diagnostic, Diagnostics, Origin};
pub use extensions::validate_schema;

/// A successfully parsed model.
#[derive(Debug)]
pub struct Parsed {
    /// The parsed schema.
    pub schema: Schema,
    /// Advisory problems that did not prevent parsing.
    pub warnings: Vec<Diagnostic>,
}

/// Failure while parsing a model source.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Invalid(Diagnostics),
}

/// Parse and lower model source text into a validated [`Schema`].
///
/// The `quent` field declares the Quent version used when writing the source.
/// Accepts Quent versions `>=0.2, <0.3`. If the header can be read, unsupported
/// versions are reported before declaration errors.
///
/// Fields, attributes, and resource capacities are sequences of one-key
/// mappings in declaration order. Declaration and annotation mappings are
/// lowered in lexicographic key order.
///
/// Diagnostics name the source `source`, or leave it unnamed when `None`. See
/// [`parse_from_file`] to read and name a file.
pub fn parse_from_str(src: impl AsRef<str>, source: Option<&str>) -> Result<Parsed, Error> {
    let src = src.as_ref();
    let mut sink = diag::Diagnostics::new(source);

    let model = deserialize::<ast::Model>(src, source, Options::default());
    let header;
    let quent = match &model {
        Ok(model) => &model.quent,
        Err(_) => {
            // Read the header separately so version errors take precedence.
            // Ignored values use untyped decoding, so allow non-finite floats.
            let options = serde_saphyr::options! {
                non_finite_float_policy: NonFiniteFloatPolicy::PassThrough,
            };
            header = deserialize::<version::Header>(src, source, options)?;
            &header.quent
        }
    };
    version::validate(quent, &mut sink);
    if sink.has_errors() {
        return Err(Error::Invalid(sink));
    }

    let model = model?;
    let schema = match lower::lower(&model, &mut sink) {
        Some(schema) => schema,
        None => {
            if !sink.has_errors() {
                sink.error("", "schema could not be built", None);
            }
            return Err(Error::Invalid(sink));
        }
    };
    if sink.has_errors() {
        return Err(Error::Invalid(sink));
    }

    extensions::nvtx::validate_processes(&schema, &model, &mut sink);
    if sink.has_errors() {
        return Err(Error::Invalid(sink));
    }
    let warnings = validate_schema(&schema, source).map_err(Error::Invalid)?;
    Ok(Parsed { schema, warnings })
}

fn deserialize<'de, T: Deserialize<'de>>(
    src: &'de str,
    source: Option<&str>,
    options: Options,
) -> Result<T, Error> {
    serde_saphyr::from_str_with_options(src, options).map_err(|error| {
        let mut sink = Diagnostics::new(source);
        let location = error
            .location()
            .map(|location| (location.line() as usize, location.column() as usize));
        sink.error_at(
            location,
            UserMessageFormatter.format_message(&error).into_owned(),
        );
        Error::Invalid(sink)
    })
}

/// Read a model file and parse it via [`parse_from_str`], naming it by path.
pub fn parse_from_file(path: impl AsRef<Path>) -> Result<Parsed, Error> {
    let path = path.as_ref();
    let src = std::fs::read_to_string(path)?;
    parse_from_str(&src, Some(&path.display().to_string()))
}
