// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema::{annotations::Annotations, field::Field};
use crate::{Identifier, Path};

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Record {
    /// The path of the record.
    path: Path,
    /// The fields of the record.
    fields: Vec<Field>,
    /// Annotations of this record.
    annotations: Annotations,
}

impl Record {
    pub(crate) fn from_parts(
        path: Path,
        fields: impl IntoIterator<Item = Field>,
        annotations: Annotations,
    ) -> Self {
        Self {
            path,
            fields: fields.into_iter().collect(),
            annotations,
        }
    }

    /// The path of the record.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The annotations of this record.
    pub fn annotations(&self) -> &Annotations {
        &self.annotations
    }

    /// The field declared under `name`, if any.
    pub fn field(&self, name: &Identifier) -> Option<&Field> {
        self.fields().find(|item| item.name() == name)
    }

    /// The declared fields, in schema order.
    pub fn fields(&self) -> impl ExactSizeIterator<Item = &Field> + '_ {
        self.fields.iter()
    }
}
