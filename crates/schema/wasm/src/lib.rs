// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Read-only inspection of Quent schemas from JavaScript.

mod annotations;
pub mod constraints;
mod types;

pub use annotations::{AnnotationEntry, AnnotationsView};
pub use constraints::*;
pub use types::{DataTypeKind, DataTypeView};

use std::rc::Rc;

use quent_schema::{Entity, Event, Field, Identifier, Path, Record, Schema};
use wasm_bindgen::prelude::*;

/// An absolute declaration path with individually addressable namespace segments.
#[wasm_bindgen]
pub struct SchemaPath(Path);

/// A schema and its declarations in schema order.
#[wasm_bindgen]
pub struct SchemaInspector(Rc<Schema>);

#[derive(Clone)]
#[wasm_bindgen]
pub struct EntityView {
    schema: Rc<Schema>,
    path: Path,
}

#[wasm_bindgen]
pub struct RecordView(Record);

#[wasm_bindgen]
pub struct EventView {
    event: Event,
    location: String,
}

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum EventCardinality {
    Once = "once",
    Multi = "multi",
}

#[wasm_bindgen]
pub struct FieldView {
    field: Field,
    location: String,
}

#[wasm_bindgen]
impl SchemaPath {
    /// Constructs a path, rejecting invalid identifiers.
    #[wasm_bindgen(constructor)]
    pub fn new(namespace: Vec<String>, name: String) -> Result<SchemaPath, JsError> {
        Ok(Self(Path::try_new(namespace.into_iter().chain([name]))?))
    }

    #[wasm_bindgen(getter)]
    pub fn namespace(&self) -> Vec<String> {
        self.0.namespace().iter().map(ToString::to_string).collect()
    }

    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.0.name().to_string()
    }
}

#[wasm_bindgen]
impl SchemaInspector {
    /// Opens a schema from JSON text. Unknown annotations are preserved.
    pub fn open(document: &str) -> Result<SchemaInspector, JsError> {
        let schema: Schema = serde_json::from_str(document)?;
        quent_yaml::validate_schema(&schema, None)?;
        Ok(Self(Rc::new(schema)))
    }

    /// Opens a Quent YAML model. Invalid models produce a parser error.
    #[wasm_bindgen(js_name = openFromYaml)]
    pub fn open_from_yaml(source: &str) -> Result<SchemaInspector, JsError> {
        let parsed = quent_yaml::parse_from_str(source, None)?;
        Ok(Self(Rc::new(parsed.schema)))
    }

    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.0.name().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> AnnotationsView {
        AnnotationsView(self.0.annotations().clone())
    }

    #[wasm_bindgen(getter)]
    pub fn entities(&self) -> Vec<EntityView> {
        self.0
            .entities()
            .map(|entity| self.entity_view(entity))
            .collect()
    }

    pub fn entity(&self, path: &SchemaPath) -> Option<EntityView> {
        self.0
            .entity(&path.0)
            .map(|entity| self.entity_view(entity))
    }

    #[wasm_bindgen(getter)]
    pub fn records(&self) -> Vec<RecordView> {
        self.0.records().cloned().map(RecordView).collect()
    }

    pub fn record(&self, path: &SchemaPath) -> Option<RecordView> {
        self.0.record(&path.0).cloned().map(RecordView)
    }
}

impl SchemaInspector {
    fn entity_view(&self, entity: &Entity) -> EntityView {
        EntityView {
            schema: self.0.clone(),
            path: entity.path().clone(),
        }
    }
}

impl EntityView {
    fn inner(&self) -> &Entity {
        self.schema
            .entity(&self.path)
            .expect("path belongs to the immutable schema")
    }

    fn event_view(&self, event: &Event) -> EventView {
        EventView {
            event: event.clone(),
            location: format!("{}::{}", self.path, event.name()),
        }
    }
}

#[wasm_bindgen]
impl EntityView {
    #[wasm_bindgen(getter)]
    pub fn path(&self) -> SchemaPath {
        SchemaPath(self.path.clone())
    }

    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> AnnotationsView {
        AnnotationsView(self.inner().annotations().clone())
    }

    #[wasm_bindgen(getter)]
    pub fn events(&self) -> Vec<EventView> {
        self.inner().events().map(|e| self.event_view(e)).collect()
    }

    pub fn event(&self, name: &str) -> Option<EventView> {
        self.inner()
            .event(&Identifier::try_new(name).ok()?)
            .map(|e| self.event_view(e))
    }
}

#[wasm_bindgen]
impl RecordView {
    #[wasm_bindgen(getter)]
    pub fn path(&self) -> SchemaPath {
        SchemaPath(self.0.path().clone())
    }

    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> AnnotationsView {
        AnnotationsView(self.0.annotations().clone())
    }

    #[wasm_bindgen(getter)]
    pub fn fields(&self) -> Vec<FieldView> {
        self.0
            .fields()
            .map(|f| FieldView::new(f, self.0.path()))
            .collect()
    }

    pub fn field(&self, name: &str) -> Option<FieldView> {
        self.0
            .field(&Identifier::try_new(name).ok()?)
            .map(|f| FieldView::new(f, self.0.path()))
    }
}

#[wasm_bindgen]
impl EventView {
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.event.name().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn cardinality(&self) -> EventCardinality {
        self.event.cardinality().into()
    }

    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> AnnotationsView {
        AnnotationsView(self.event.annotations().clone())
    }

    #[wasm_bindgen(getter)]
    pub fn fields(&self) -> Vec<FieldView> {
        self.event
            .fields()
            .map(|f| FieldView::new(f, &self.location))
            .collect()
    }

    pub fn field(&self, name: &str) -> Option<FieldView> {
        self.event
            .field(&Identifier::try_new(name).ok()?)
            .map(|f| FieldView::new(f, &self.location))
    }
}

impl From<quent_schema::Cardinality> for EventCardinality {
    fn from(value: quent_schema::Cardinality) -> Self {
        match value {
            quent_schema::Cardinality::Once => Self::Once,
            quent_schema::Cardinality::Multi => Self::Multi,
        }
    }
}

impl FieldView {
    fn new(field: &Field, parent: impl std::fmt::Display) -> Self {
        Self {
            field: field.clone(),
            location: format!("{parent}.{}", field.name()),
        }
    }
}

#[wasm_bindgen]
impl FieldView {
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.field.name().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> AnnotationsView {
        AnnotationsView(self.field.annotations().clone())
    }

    #[wasm_bindgen(getter, js_name = dataType)]
    pub fn data_type(&self) -> DataTypeView {
        DataTypeView {
            ty: self.field.ty().clone(),
            location: self.location.clone(),
        }
    }
}
