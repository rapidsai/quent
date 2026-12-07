// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Plain schema data types

use crate::Path;
use crate::schema::{
    annotations::Annotations, entity::Entity, identifier::Identifier, record::Record,
};

pub mod annotations;
pub mod constraint;
pub mod data_type;
pub mod entity;
pub mod event;
pub mod field;
pub mod identifier;
pub mod metadata;
pub mod path;
pub mod record;

/// A schema defines an application's event model, including its entities, the
/// events they can emit, and the record types available to event payloads.
///
/// The base schema elements provide the information needed to read and write
/// events. Most schema elements can also carry opaque [constraint
/// annotations](crate::Constraint) that define additional semantics of the
/// model. See `quent-constraints`.
///
/// # Schema equality
///
/// Equality includes collection order, documentation, and all annotations.
///
/// # Serialization and deserialization
///
/// The `serde` feature enables serialization and deserialization of schemas.
/// Successful deserialization means the input can be represented as a `Schema`,
/// but does not guarantee the `Schema` forms a valid application event model.
/// Before relying on its semantic validity, call `quent_constraints::validate`
/// with the constraints you rely on.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schema {
    /// The name of the model.
    name: Identifier,
    /// The [`Entity`]s of the model.
    entities: Vec<Entity>,
    /// The [`Record`]s of the model.
    records: Vec<Record>,
    /// Annotations of this schema.
    annotations: Annotations,
}

impl Schema {
    /// Constructs a schema with entities and records in their respective
    /// iteration order.
    ///
    /// The caller must ensure that each qualified path is unique across both
    /// collections.
    pub(crate) fn from_parts(
        name: Identifier,
        entities: impl IntoIterator<Item = Entity>,
        records: impl IntoIterator<Item = Record>,
        annotations: Annotations,
    ) -> Self {
        Self {
            name,
            entities: entities.into_iter().collect(),
            records: records.into_iter().collect(),
            annotations,
        }
    }

    /// The name of the model.
    pub fn name(&self) -> &Identifier {
        &self.name
    }

    /// The annotations of this schema.
    pub fn annotations(&self) -> &Annotations {
        &self.annotations
    }

    /// Returns the entity declared at `path`, if any.
    pub fn entity(&self, path: &Path) -> Option<&Entity> {
        self.entities().find(|item| item.path() == path)
    }

    /// The declared entities, in schema order.
    pub fn entities(&self) -> impl ExactSizeIterator<Item = &Entity> + '_ {
        self.entities.iter()
    }

    /// Returns the record declared at `path`, if any.
    pub fn record(&self, path: &Path) -> Option<&Record> {
        self.records().find(|item| item.path() == path)
    }

    /// The declared records, in schema order.
    pub fn records(&self) -> impl ExactSizeIterator<Item = &Record> + '_ {
        self.records.iter()
    }
}

#[cfg(test)]
mod tests {
    use crate::builder::{AnnotationsBuilder, SchemaBuilder};

    #[test]
    fn equality_includes_sequence_order() {
        use crate::DataType;
        use crate::test_utils::{entity, event, field, record, schema};

        let fields = [field("z", DataType::U64), field("a", DataType::U64)];
        assert_ne!(
            event("E", fields.clone()),
            event("E", fields.clone().into_iter().rev())
        );
        assert_ne!(
            record("R", fields.clone()),
            record("R", fields.into_iter().rev())
        );

        let events = [event("z", []), event("a", [])];
        assert_ne!(
            entity("E", events.clone()),
            entity("E", events.clone().into_iter().rev())
        );
        let entities = [entity("Z", events.clone()), entity("A", events)];
        let records = [record("Y", []), record("B", [])];
        let model = schema("Demo", entities.clone(), records.clone());
        assert_ne!(
            model,
            schema("Demo", entities.clone().into_iter().rev(), records.clone())
        );
        assert_ne!(model, schema("Demo", entities, records.into_iter().rev()));

        let constraints = |names: [&str; 2]| {
            names
                .into_iter()
                .fold(AnnotationsBuilder::new(), |builder, name| {
                    builder.with_constraint(name, None)
                })
                .build()
                .unwrap()
        };
        assert_ne!(constraints(["z", "a"]), constraints(["a", "z"]));
    }

    #[test]
    fn equality_includes_annotation_content_and_order() {
        let model = |docs: &str, keys: [&str; 2], value: &str| {
            let mut annotations = AnnotationsBuilder::new().with_docs(docs);
            for name in keys {
                annotations = annotations.with_metadata(name, Some(value.to_owned()));
            }
            SchemaBuilder::try_new("Demo")
                .unwrap()
                .with_annotations(annotations.build().unwrap())
                .build()
                .unwrap()
        };
        let original = model("Docs", ["z", "a"], "value");
        assert_eq!(original, model("Docs", ["z", "a"], "value"));
        assert_ne!(original, model("Docs ", ["z", "a"], "value"));
        assert_ne!(original, model("Docs", ["z", "a"], "Value"));
        assert_ne!(original, model("Docs", ["a", "z"], "value"));
    }
}
