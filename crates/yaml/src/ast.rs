// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! The shape a YAML model file deserializes into.
//!
//! These types mirror the YAML one to one. Names stay as plain strings and are
//! checked when the schema is built.
//!
//! Each element carries its own doc, constraints, and metadata instead of
//! sharing them through one common struct. Folding those in would need serde's
//! `flatten`, which cannot report unknown keys — and a clear error for a
//! mistyped key is worth more than saving the repetition.

use std::collections::{
    BTreeMap,
    btree_map::{Entry, VacantEntry},
};
use std::fmt;
use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, Visitor};

use crate::extensions::{
    dag::{DagEntityDecl, DagRelationField},
    fsm::FsmSpec,
    log::LogSpec,
    metric::MetricSpec,
    os::OsType,
    reference::{RefForm, ScopeForm},
    resource::{ResourceBoundsField, ResourceDecl, UsesForm},
};

/// A mapping of annotation names to optional scalar payloads.
pub(crate) type AnnotationMap = BTreeMap<String, Option<String>>;

/// A whole model file.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Model {
    pub(crate) quent: String,
    pub(crate) model: String,
    #[serde(default)]
    pub(crate) doc: Option<String>,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) constraints: AnnotationMap,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) metadata: AnnotationMap,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) records: BTreeMap<String, Record>,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) entities: BTreeMap<String, Entity>,
    #[serde(default)]
    pub(crate) integrations: Integrations,

    // Built-in extension AST nodes.
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) fsms: BTreeMap<String, FsmSpec>,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) logs: BTreeMap<String, LogSpec>,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) metrics: BTreeMap<String, MetricSpec>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Integrations {
    #[serde(default)]
    pub(crate) nvtx: bool,
}

/// A record: named fields plus annotations.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    #[serde(default)]
    pub(crate) doc: Option<String>,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) constraints: AnnotationMap,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) metadata: AnnotationMap,
    #[serde(default)]
    pub(crate) fields: Vec<NamedField>,
}

/// An entity: named events plus annotations.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entity {
    #[serde(default)]
    pub(crate) doc: Option<String>,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) constraints: AnnotationMap,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) metadata: AnnotationMap,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) events: BTreeMap<String, Event>,

    // Built-in extension AST nodes.
    #[serde(default)]
    pub(crate) resource: Option<ResourceDecl>,
    #[serde(default)]
    pub(crate) dag: Option<DagEntityDecl>,
}

/// An entity event.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Event {
    #[serde(default)]
    pub(crate) doc: Option<String>,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) constraints: AnnotationMap,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) metadata: AnnotationMap,
    #[serde(default)]
    pub(crate) multi: bool,
    #[serde(default)]
    pub(crate) attributes: Vec<NamedField>,
}

/// Read a mapping and reject keys that deserialize to the same string.
///
/// With `serde-saphyr`'s default [`DuplicateKeyPolicy::Error`], bare `0` and
/// quoted `'0'` pass the YAML duplicate check as distinct keys. Its [conversion
/// to Rust strings] maps both to `"0"`. Serde's default map deserializer then
/// keeps the last value, so reordering an [unordered YAML mapping] can change
/// the result.
///
/// [`DuplicateKeyPolicy::Error`]: https://docs.rs/serde-saphyr/2.2.0/serde_saphyr/#duplicate-keys
/// [conversion to Rust strings]: https://docs.rs/serde-saphyr/2.2.0/serde_saphyr/#rust-types-as-schema
/// [unordered YAML mapping]: https://yaml.org/spec/1.2.2/#3221-mapping-key-order
pub(crate) fn deserialize_unique_string_map<'de, D, V>(
    deserializer: D,
) -> Result<BTreeMap<String, V>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct UniqueKey<'a, V>(&'a mut BTreeMap<String, V>);

    impl<'de, 'a, V> DeserializeSeed<'de> for UniqueKey<'a, V> {
        type Value = VacantEntry<'a, String, V>;

        fn deserialize<D: Deserializer<'de>>(
            self,
            deserializer: D,
        ) -> Result<Self::Value, D::Error> {
            let key = String::deserialize(deserializer)?;
            match self.0.entry(key) {
                Entry::Vacant(entry) => Ok(entry),
                Entry::Occupied(entry) => Err(de::Error::custom(format!(
                    "duplicate mapping key {:?}",
                    entry.key()
                ))),
            }
        }
    }

    struct MappingVisitor<V>(PhantomData<V>);

    impl<'de, V: Deserialize<'de>> Visitor<'de> for MappingVisitor<V> {
        type Value = BTreeMap<String, V>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a mapping")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut entries = BTreeMap::new();
            // Report collisions from the seed so serde-saphyr can attach the key location.
            while let Some(entry) = map.next_key_seed(UniqueKey(&mut entries))? {
                entry.insert(map.next_value()?);
            }
            Ok(entries)
        }
    }

    deserializer.deserialize_map(MappingVisitor(PhantomData))
}

/// A named entry written as a mapping with exactly one key.
///
/// YAML represents ordered mappings as [sequences of one-key mappings].
/// The sequence determines field or capacity order and allows
/// [compact block entries] such as `- count: u32`.
///
/// [sequences of one-key mappings]: https://yaml.org/spec/1.2.2/#3221-mapping-key-order
/// [compact block entries]: https://yaml.org/spec/1.2.2/#example-compact-block-mappings
#[derive(Debug)]
pub(crate) struct NamedEntry<T> {
    pub(crate) name: String,
    pub(crate) value: T,
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for NamedEntry<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EntryVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for EntryVisitor<T> {
            type Value = NamedEntry<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping with exactly one entry")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                // A misindented sibling can leave the first key without a value.
                let Some((name, value)) = map.next_entry::<String, Option<T>>()? else {
                    return Err(de::Error::custom(
                        "expected a mapping with exactly one entry",
                    ));
                };
                if let Some(extra) = map.next_key::<String>()? {
                    return Err(de::Error::custom(format!(
                        "expected a mapping with exactly one entry, found multiple keys including {name:?} and {extra:?}"
                    )));
                }
                let value = value
                    .ok_or_else(|| de::Error::custom(format!("missing value for key {name:?}")))?;
                Ok(NamedEntry { name, value })
            }
        }

        deserializer.deserialize_map(EntryVisitor(PhantomData))
    }
}

pub(crate) type NamedField = NamedEntry<Field>;

/// A field definition.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum Field {
    /// A type without annotations.
    Bare(TypeExpr),
    /// A type with annotations.
    Full(Box<FieldBody>),

    // Built-in extension AST nodes.
    /// An attribute carrying a resource's bounds.
    ResourceBounds(ResourceBoundsField),
    /// A targeted DAG topology reference.
    DagRelation(DagRelationField),
}

/// The mapping form of a field: a type plus annotations.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FieldBody {
    pub(crate) r#type: TypeExpr,
    #[serde(default)]
    pub(crate) doc: Option<String>,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) constraints: AnnotationMap,
    #[serde(default, deserialize_with = "deserialize_unique_string_map")]
    pub(crate) metadata: AnnotationMap,
}

/// A field's type.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum TypeExpr {
    // Core type expressions.
    /// A reserved bare type keyword.
    Keyword(TypeKeyword),
    /// The name of a record.
    Record(String),
    /// A list of another type.
    List(ListType),
    /// An optional value of another type.
    Option(OptionType),

    // Built-in extension AST nodes.
    /// A canonical operating-system identity record.
    Os(OsType),
    /// A targeted entity reference with optional data.
    Ref(RefForm),
    /// A tree-forming entity reference with optional data.
    Scope(ScopeForm),
    /// A reference claiming capacity from a resource.
    Uses(UsesForm),
}

/// Reserved bare type keywords.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TypeKeyword {
    Bool,
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    String,
    Uuid,
    Dynamic,
    Ref,
}

/// The list form: a sequence of another type.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ListType {
    pub(crate) list: Box<TypeExpr>,
}

/// The option form: a value that may be absent.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OptionType {
    pub(crate) option: Box<TypeExpr>,
}
