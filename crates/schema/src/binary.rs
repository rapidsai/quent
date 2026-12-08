// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! This module exists solely to embed schemas in generated code at build time
//! and decode them at runtime. Both the format and its read/write API are
//! provisional.

use std::io::{self, Read, Write};

use crate::Schema;

impl Schema {
    /// Writes this schema in binary form.
    ///
    /// # Format stability
    ///
    /// The encoding is unstable and intended for internal use only. Read the
    /// output with [`Self::read_binary`] from the same crate version.
    ///
    /// # Errors
    ///
    /// Returns an error if encoding or writing the schema fails.
    #[doc(hidden)]
    pub fn write_binary(&self, mut writer: impl Write) -> io::Result<()> {
        let bytes = postcard::to_allocvec(self).map_err(io::Error::other)?;
        writer.write_all(&bytes)
    }

    /// Reads one binary schema through the end of the input.
    ///
    /// # Format stability
    ///
    /// The encoding is unstable and intended for internal use only. Use input
    /// produced by [`Self::write_binary`] from the same crate version.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if reading fails or `InvalidData` if the input does
    /// not contain exactly one encoded schema.
    #[doc(hidden)]
    pub fn read_binary(mut reader: impl Read) -> io::Result<Self> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        let (schema, remaining) = postcard::take_from_bytes(&bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        if !remaining.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "trailing binary schema data",
            ));
        }
        Ok(schema)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::schema;

    #[test]
    fn rejects_truncated_messages_and_trailing_bytes() {
        let mut bytes = Vec::new();
        schema("Demo", [], []).write_binary(&mut bytes).unwrap();

        let truncated = &bytes[..bytes.len() - 1];
        assert_eq!(
            Schema::read_binary(truncated).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        bytes.push(0);
        assert_eq!(
            Schema::read_binary(bytes.as_slice()).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
}
