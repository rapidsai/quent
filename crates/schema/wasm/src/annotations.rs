// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_schema::{Annotations, Constraint, schema::metadata::Metadata};
use wasm_bindgen::prelude::*;

/// Documentation and opaque annotation entries in declaration order.
#[wasm_bindgen]
pub struct AnnotationsView(pub(crate) Owner);

pub(crate) enum Owner {
    Schema(std::rc::Rc<quent_schema::Schema>),
    Entity(crate::EntityView),
    Record(crate::RecordView),
    Event(crate::EventView),
    Field(crate::FieldView),
    Reference(crate::DataTypeView),
}

impl AnnotationsView {
    fn inner(&self) -> &Annotations {
        match &self.0 {
            Owner::Schema(schema) => schema.annotations(),
            Owner::Entity(entity) => entity.inner().annotations(),
            Owner::Record(record) => record.inner().annotations(),
            Owner::Event(event) => event.inner().annotations(),
            Owner::Field(field) => field.inner().annotations(),
            Owner::Reference(reference) => match reference.inner() {
                quent_schema::DataType::EntityRef { annotations, .. } => annotations,
                _ => unreachable!("only entity references have type annotations"),
            },
        }
    }
}

/// A named constraint or metadata entry with optional string data.
///
/// An empty string is distinct from absent data.
#[wasm_bindgen(getter_with_clone)]
pub struct AnnotationEntry {
    /// The name used to look up this entry in its annotation collection.
    #[wasm_bindgen(readonly)]
    pub name: String,
    /// The entry's string payload, if one was supplied.
    #[wasm_bindgen(readonly)]
    pub data: Option<String>,
}

#[wasm_bindgen]
impl AnnotationsView {
    /// Documentation text, if supplied.
    #[wasm_bindgen(getter)]
    pub fn docs(&self) -> Option<String> {
        self.inner().docs().map(str::to_owned)
    }

    /// Named constraints in schema order, including those with no payload.
    #[wasm_bindgen(getter)]
    pub fn constraints(&self) -> Vec<AnnotationEntry> {
        self.inner()
            .constraints()
            .map(AnnotationEntry::from)
            .collect()
    }

    /// Returns the named constraint, if present.
    pub fn constraint(&self, name: &str) -> Option<AnnotationEntry> {
        self.inner().constraint(name).map(AnnotationEntry::from)
    }

    /// Metadata entries in schema order, including those with no payload.
    #[wasm_bindgen(getter)]
    pub fn metadata(&self) -> Vec<AnnotationEntry> {
        self.inner()
            .metadata_entries()
            .map(AnnotationEntry::from)
            .collect()
    }

    /// Returns the named metadata entry, if present.
    #[wasm_bindgen(js_name = metadataEntry)]
    pub fn metadata_entry(&self, name: &str) -> Option<AnnotationEntry> {
        self.inner().metadata(name).map(AnnotationEntry::from)
    }
}

impl From<&Constraint> for AnnotationEntry {
    fn from(entry: &Constraint) -> Self {
        Self {
            name: entry.name().into(),
            data: entry.data().map(str::to_owned),
        }
    }
}

impl From<&Metadata> for AnnotationEntry {
    fn from(entry: &Metadata) -> Self {
        Self {
            name: entry.name().into(),
            data: entry.data().map(str::to_owned),
        }
    }
}
