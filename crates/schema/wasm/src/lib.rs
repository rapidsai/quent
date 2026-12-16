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

use quent_schema::{Entity, Event, Field, Path, Record, Schema};
use wasm_bindgen::prelude::*;

/// An absolute declaration path with individually addressable namespace
/// segments.
#[wasm_bindgen]
pub struct SchemaPath(Path);

/// Read-only access to the declarations and annotations of a validated schema.
///
/// Views obtained from the inspector remain usable after the inspector is
/// freed.
#[wasm_bindgen]
pub struct SchemaInspector(Rc<Schema>);

/// An entity declaration and the events its instances can emit, in schema
/// order.
#[derive(Clone)]
#[wasm_bindgen]
pub struct EntityView {
    schema: Rc<Schema>,
    index: usize,
}

/// A named record type and its fields in schema order.
#[derive(Clone)]
#[wasm_bindgen]
pub struct RecordView {
    schema: Rc<Schema>,
    index: usize,
}

/// An event an entity can emit, with its cardinality and ordered payload
/// fields.
#[derive(Clone)]
#[wasm_bindgen]
pub struct EventView {
    entity: EntityView,
    index: usize,
}

/// How often an entity instance may emit an event: `once` permits zero or one
/// occurrence, and `multi` permits zero or more.
#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum EventCardinality {
    Once = "once",
    Multi = "multi",
}

/// A named field of an event payload or record, with its data type and
/// annotations.
#[derive(Clone)]
#[wasm_bindgen]
pub struct FieldView {
    parent: FieldParent,
    index: usize,
}

#[derive(Clone)]
enum FieldParent {
    Event(EventView),
    Record(RecordView),
}

#[wasm_bindgen]
impl SchemaPath {
    /// Constructs an absolute path from namespace segments followed by a name.
    /// Returns no path if the list is empty or a segment is invalid.
    #[wasm_bindgen(js_name = tryFromSegments)]
    pub fn try_from_segments(segments: Vec<String>) -> Option<SchemaPath> {
        Path::try_new(segments).ok().map(Self)
    }

    /// Parses an absolute path with segments separated by `::`.
    /// Returns no path if the string is invalid.
    #[wasm_bindgen(js_name = tryFromString)]
    pub fn try_from_string(path: &str) -> Option<SchemaPath> {
        path.parse().ok().map(Self)
    }

    /// Namespace segments from outermost to innermost. A top-level declaration
    /// has an empty namespace.
    #[wasm_bindgen(getter)]
    pub fn namespace(&self) -> Vec<String> {
        self.0.namespace().iter().map(ToString::to_string).collect()
    }

    /// The final segment of the path, without its namespace.
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.0.name().to_string()
    }

    /// Returns the absolute path with segments separated by `::`.
    #[wasm_bindgen(js_name = toString)]
    pub fn to_qualified_string(&self) -> String {
        self.0.to_string()
    }
}

#[wasm_bindgen]
impl SchemaInspector {
    /// Opens a schema from JSON text, preserving unknown annotations.
    ///
    /// # Errors
    ///
    /// Returns an error if decoding fails or the schema violates constraints.
    pub fn open(document: &str) -> Result<SchemaInspector, JsError> {
        let schema: Schema = serde_json::from_str(document)?;
        quent_yaml::validate_schema(&schema, None)?;
        Ok(Self(Rc::new(schema)))
    }

    /// Opens a Quent YAML model.
    ///
    /// # Errors
    ///
    /// Returns an error if decoding fails or the schema violates constraints.
    #[wasm_bindgen(js_name = openFromYaml)]
    pub fn open_from_yaml(source: &str) -> Result<SchemaInspector, JsError> {
        let parsed = quent_yaml::parse_from_str(source, None)?;
        Ok(Self(Rc::new(parsed.schema)))
    }

    /// The name of the application event model.
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.0.name().to_string()
    }

    /// Annotations attached to the schema as a whole.
    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> AnnotationsView {
        AnnotationsView(annotations::Owner::Schema(self.0.clone()))
    }

    /// All entity declarations in schema order.
    #[wasm_bindgen(getter)]
    pub fn entities(&self) -> Vec<EntityView> {
        (0..self.0.entities().len())
            .map(|index| self.entity_view(index))
            .collect()
    }

    /// Returns the entity at the given absolute path, if present.
    pub fn entity(&self, path: &SchemaPath) -> Option<EntityView> {
        self.0
            .entities()
            .position(|entity| entity.path() == &path.0)
            .map(|index| self.entity_view(index))
    }

    /// All record declarations in schema order.
    #[wasm_bindgen(getter)]
    pub fn records(&self) -> Vec<RecordView> {
        (0..self.0.records().len())
            .map(|index| self.record_view(index))
            .collect()
    }

    /// Returns the record at the given absolute path, if present.
    pub fn record(&self, path: &SchemaPath) -> Option<RecordView> {
        self.0
            .records()
            .position(|record| record.path() == &path.0)
            .map(|index| self.record_view(index))
    }
}

impl SchemaInspector {
    fn entity_view(&self, index: usize) -> EntityView {
        EntityView {
            schema: self.0.clone(),
            index,
        }
    }
    fn record_view(&self, index: usize) -> RecordView {
        RecordView {
            schema: self.0.clone(),
            index,
        }
    }
}

impl EntityView {
    fn inner(&self) -> &Entity {
        self.schema
            .entities()
            .nth(self.index)
            .expect("entity belongs to the immutable schema")
    }

    fn event_view(&self, index: usize) -> EventView {
        EventView {
            entity: self.clone(),
            index,
        }
    }
}

impl RecordView {
    fn inner(&self) -> &Record {
        self.schema
            .records()
            .nth(self.index)
            .expect("record belongs to the immutable schema")
    }
}

impl EventView {
    fn inner(&self) -> &Event {
        self.entity
            .inner()
            .events()
            .nth(self.index)
            .expect("event belongs to the immutable entity")
    }
}

#[wasm_bindgen]
impl EntityView {
    /// The absolute path of this entity.
    #[wasm_bindgen(getter)]
    pub fn path(&self) -> SchemaPath {
        SchemaPath(self.inner().path().clone())
    }

    /// Annotations attached to the entity declaration.
    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> AnnotationsView {
        AnnotationsView(annotations::Owner::Entity(self.clone()))
    }

    /// The events this entity can emit, in schema order.
    #[wasm_bindgen(getter)]
    pub fn events(&self) -> Vec<EventView> {
        (0..self.inner().events().len())
            .map(|index| self.event_view(index))
            .collect()
    }

    /// Returns the named event in this entity, if present.
    pub fn event(&self, name: &str) -> Option<EventView> {
        self.inner()
            .events()
            .position(|event| event.name() == name)
            .map(|index| self.event_view(index))
    }
}

#[wasm_bindgen]
impl RecordView {
    /// The absolute path of this record.
    #[wasm_bindgen(getter)]
    pub fn path(&self) -> SchemaPath {
        SchemaPath(self.inner().path().clone())
    }

    /// Annotations attached to the record declaration.
    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> AnnotationsView {
        AnnotationsView(annotations::Owner::Record(self.clone()))
    }

    /// The fields of this record in schema order.
    #[wasm_bindgen(getter)]
    pub fn fields(&self) -> Vec<FieldView> {
        (0..self.inner().fields().len())
            .map(|index| FieldView {
                parent: FieldParent::Record(self.clone()),
                index,
            })
            .collect()
    }

    /// Returns the named field in this record, if present.
    pub fn field(&self, name: &str) -> Option<FieldView> {
        self.inner()
            .fields()
            .position(|field| field.name() == name)
            .map(|index| FieldView {
                parent: FieldParent::Record(self.clone()),
                index,
            })
    }
}

#[wasm_bindgen]
impl EventView {
    /// The event name within its declaring entity.
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.inner().name().to_string()
    }

    /// How often one instance of the entity may emit this event.
    #[wasm_bindgen(getter)]
    pub fn cardinality(&self) -> EventCardinality {
        self.inner().cardinality().into()
    }

    /// Annotations attached to the event declaration.
    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> AnnotationsView {
        AnnotationsView(annotations::Owner::Event(self.clone()))
    }

    /// The payload fields of this event in schema order.
    #[wasm_bindgen(getter)]
    pub fn fields(&self) -> Vec<FieldView> {
        (0..self.inner().fields().len())
            .map(|index| FieldView {
                parent: FieldParent::Event(self.clone()),
                index,
            })
            .collect()
    }

    /// Returns the named payload field in this event, if present.
    pub fn field(&self, name: &str) -> Option<FieldView> {
        self.inner()
            .fields()
            .position(|field| field.name() == name)
            .map(|index| FieldView {
                parent: FieldParent::Event(self.clone()),
                index,
            })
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
    fn inner(&self) -> &Field {
        match &self.parent {
            FieldParent::Event(event) => event.inner().fields().nth(self.index),
            FieldParent::Record(record) => record.inner().fields().nth(self.index),
        }
        .expect("field belongs to its immutable parent")
    }
}

#[wasm_bindgen]
impl FieldView {
    /// The field name within its event or record.
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.inner().name().to_string()
    }

    /// Annotations attached to the field declaration.
    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> AnnotationsView {
        AnnotationsView(annotations::Owner::Field(self.clone()))
    }

    /// The schema type of values carried by this field.
    #[wasm_bindgen(getter, js_name = dataType)]
    pub fn data_type(&self) -> DataTypeView {
        DataTypeView {
            field: self.clone(),
            depth: 0,
        }
    }
}
