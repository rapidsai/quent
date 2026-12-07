// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema::{annotations::Annotations, field::Field, identifier::Identifier};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Cardinality {
    /// The event can be emitted zero or one time.
    Once,
    /// The event can be emitted zero or multiple times.
    Multi,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Event {
    /// The name of the event.
    name: Identifier,
    /// The [`Cardinality`] of the event.
    cardinality: Cardinality,
    /// The payload fields of the event.
    payload: Vec<Field>,
    /// Annotations of this event.
    annotations: Annotations,
}

impl Event {
    pub(crate) fn from_parts(
        name: Identifier,
        cardinality: Cardinality,
        payload: impl IntoIterator<Item = Field>,
        annotations: Annotations,
    ) -> Self {
        Self {
            name,
            cardinality,
            payload: payload.into_iter().collect(),
            annotations,
        }
    }

    /// The name of the event.
    pub fn name(&self) -> &Identifier {
        &self.name
    }

    /// The [`Cardinality`] of the event.
    pub fn cardinality(&self) -> Cardinality {
        self.cardinality
    }

    /// The annotations of this event.
    pub fn annotations(&self) -> &Annotations {
        &self.annotations
    }

    /// The payload field declared under `name`, if any.
    pub fn field(&self, name: &Identifier) -> Option<&Field> {
        self.fields().find(|item| item.name() == name)
    }

    /// The payload fields, in schema order.
    pub fn fields(&self) -> impl ExactSizeIterator<Item = &Field> + '_ {
        self.payload.iter()
    }
}
