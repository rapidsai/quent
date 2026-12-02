// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! The Quent built-in metric stream constraint.
//!
//! A metric stream is an entity with events that record scalar values. Each
//! entity instance identifies a time series. Each occurrence of a sample
//! event records a timestamped value for that series. The stream's optional
//! unit is preserved as supplied and applies to every sample.
//!
//! The metric stream defines no relative order for samples from the same
//! entity instance that share a timestamp.
//!
//! Instrumentation generation treats sample events as ordinary repeatable
//! events. Consumers can inspect [`MetricDefinition`] to identify the sample
//! events and read their shared unit.
//!
//! ## Requirements
//!
//! For every entity carrying this constraint:
//!
//! 1. The stream declares at least one sample event by [`Identifier`]. Sample
//!    event names are unique within the definition.
//! 2. Every sample name identifies an event on the entity.
//! 3. Every sample event has [`Cardinality::Multi`].
//! 4. Every sample event has a required `value` field. The field has the same
//!    type on every sample event and uses a signed integer, unsigned integer,
//!    or floating-point [`DataType`].
//! 5. Additional events and event fields are allowed and have no
//!    metric-specific meaning.
//! 6. The constraint appears only on the metric stream entity.

use std::collections::BTreeSet;

use quent_constraints::{Constraint, utils::bullet_list};
use quent_schema::{
    Cardinality, DataType, Entity, Identifier, Path,
    visitor::{Cursor, Element, Visitor},
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

mod builder;

pub use builder::{MetricEntityBuilder, MetricEntityBuilderError, SampleDecl};

/// Definition carried by a metric stream entity's constraint annotation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MetricDefinition {
    samples: BTreeSet<Identifier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMetricDefinition {
    samples: Vec<Identifier>,
    unit: Option<String>,
}

impl MetricDefinition {
    /// Constraint identifier.
    pub const NAME: &'static str = "quent.metric.v0.1.0";

    /// Create a validated metric definition.
    ///
    /// # Errors
    ///
    /// Returns an error if there are no sample event names or a name is repeated.
    pub fn new(
        sample_names: impl IntoIterator<Item = Identifier>,
        unit: Option<String>,
    ) -> Result<Self, MetricDefinitionError> {
        let mut samples = BTreeSet::new();
        for name in sample_names {
            if samples.contains(&name) {
                return Err(MetricDefinitionError::DuplicateSample { name });
            }
            samples.insert(name);
        }
        if samples.is_empty() {
            return Err(MetricDefinitionError::EmptySamples);
        }
        Ok(Self { samples, unit })
    }

    /// Decode the metric definition on `entity`, or return `None` if the
    /// annotation is absent.
    pub fn from_entity(entity: &Entity) -> Option<Result<Self, MetricDefinitionError>> {
        let constraint = entity.annotations().constraint(Self::NAME)?;
        Some(Self::decode(constraint.data()))
    }

    /// Return the sample event names.
    pub fn samples(&self) -> impl ExactSizeIterator<Item = &Identifier> {
        self.samples.iter()
    }

    /// Return the unit as supplied, if specified.
    pub fn unit(&self) -> Option<&str> {
        self.unit.as_deref()
    }

    /// Encode this definition as a constraint payload.
    ///
    /// # Errors
    ///
    /// Returns an error if serialization fails.
    pub fn constraint_data(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    fn decode(data: Option<&str>) -> Result<Self, MetricDefinitionError> {
        let data = data.ok_or(MetricDefinitionError::MissingData)?;
        if !data.trim_start().starts_with('{') {
            return Err(MetricDefinitionError::ExpectedObject);
        }
        let raw: RawMetricDefinition = serde_json::from_str(data)?;
        Self::new(raw.samples, raw.unit)
    }
}

/// A malformed metric definition payload.
#[derive(Debug, Error)]
pub enum MetricDefinitionError {
    #[error("constraint data is missing")]
    MissingData,
    #[error("constraint data must be a JSON object")]
    ExpectedObject,
    #[error("failed to decode metric definition: {0}")]
    MalformedData(#[from] serde_json::Error),
    #[error("a metric stream must declare at least one sample event")]
    EmptySamples,
    #[error("sample event \"{name}\" is declared more than once")]
    DuplicateSample { name: Identifier },
}

/// Validates metric stream entity annotations against their sample events.
#[derive(Default)]
pub struct MetricConstraint {
    errors: Vec<MetricError>,
}

impl Constraint for MetricConstraint {
    const NAME: &'static str = MetricDefinition::NAME;
}

impl Visitor for MetricConstraint {
    type Output = Result<(), MetricError>;

    fn visit(&mut self, cursor: &Cursor) {
        match cursor.current() {
            Element::Entity(entity) => match MetricDefinition::from_entity(entity) {
                Some(Ok(definition)) => check_samples(entity, &definition, &mut self.errors),
                Some(Err(source)) => self.errors.push(MetricError::InvalidData {
                    entity: entity.path().clone(),
                    source,
                }),
                None => {}
            },
            Element::Annotations(annotations)
                if !matches!(cursor.previous(), Some(Element::Entity(_)))
                    && annotations.has_constraint(Self::NAME) =>
            {
                self.errors.push(MetricError::Misplaced {
                    location: cursor.to_string(),
                });
            }
            _ => {}
        }
    }

    fn finish(self) -> Self::Output {
        match self.errors.len() {
            0 => Ok(()),
            1 => Err(self.errors.into_iter().next().unwrap()),
            _ => Err(MetricError::Multiple(self.errors)),
        }
    }
}

/// Return whether a schema type is valid for a metric sample's `value` field.
pub fn is_sample_value_type(ty: &DataType) -> bool {
    matches!(
        ty,
        DataType::U8
            | DataType::U16
            | DataType::U32
            | DataType::U64
            | DataType::I8
            | DataType::I16
            | DataType::I32
            | DataType::I64
            | DataType::F32
            | DataType::F64
    )
}

fn check_samples(entity: &Entity, definition: &MetricDefinition, errors: &mut Vec<MetricError>) {
    let value = Identifier::try_new("value").unwrap();
    let mut value_type = None;
    for name in definition.samples() {
        let Some(event) = entity.event(name) else {
            errors.push(MetricError::MissingSample {
                entity: entity.path().clone(),
                event: name.clone(),
            });
            continue;
        };
        if event.cardinality() != Cardinality::Multi {
            errors.push(MetricError::CardinalityMismatch {
                entity: entity.path().clone(),
                event: name.clone(),
            });
        }
        let Some(field) = event.field(&value) else {
            errors.push(MetricError::MissingValue {
                entity: entity.path().clone(),
                event: name.clone(),
            });
            continue;
        };
        let found = field.ty();
        if !is_sample_value_type(found) {
            errors.push(MetricError::NonnumericValue {
                entity: entity.path().clone(),
                event: name.clone(),
                found: Box::new(found.clone()),
            });
            continue;
        }
        let (reference_event, expected) = *value_type.get_or_insert((name, found));
        if found != expected {
            errors.push(MetricError::InconsistentValueType {
                entity: entity.path().clone(),
                event: name.clone(),
                reference_event: reference_event.clone(),
                expected: Box::new(expected.clone()),
                found: Box::new(found.clone()),
            });
        }
    }
}

/// A violation of the metric stream constraint.
#[derive(Debug, Error)]
pub enum MetricError {
    #[error("entity \"{entity}\" metric: invalid constraint data: {source}")]
    InvalidData {
        entity: Path,
        source: MetricDefinitionError,
    },
    #[error("{location}: the metric constraint is valid only on an entity")]
    Misplaced { location: String },
    #[error("entity \"{entity}\" metric: sample \"{event}\" does not match any event")]
    MissingSample { entity: Path, event: Identifier },
    #[error("entity \"{entity}\" metric: sample event \"{event}\" must be repeatable")]
    CardinalityMismatch { entity: Path, event: Identifier },
    #[error("entity \"{entity}\" metric: sample event \"{event}\" is missing a `value` field")]
    MissingValue { entity: Path, event: Identifier },
    #[error(
        "entity \"{entity}\" metric: sample event \"{event}\" must have a numeric scalar `value`, found {found:?}"
    )]
    NonnumericValue {
        entity: Path,
        event: Identifier,
        found: Box<DataType>,
    },
    #[error(
        "entity \"{entity}\" metric: sample event \"{event}\" has `value` type {found:?}, expected {expected:?} as on \"{reference_event}\""
    )]
    InconsistentValueType {
        entity: Path,
        event: Identifier,
        reference_event: Identifier,
        expected: Box<DataType>,
        found: Box<DataType>,
    },
    #[error("multiple metric violations:\n{}", bullet_list(.0))]
    Multiple(Vec<MetricError>),
}
