// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::collections::HashSet;

use quent_schema::{
    Annotations, Cardinality, DataType, Entity, Event, Field, Identifier, Path,
    builder::{AnnotationsBuilder, BuilderError, EntityBuilder, EventBuilder},
};
use thiserror::Error;

use crate::{MetricDefinition, MetricDefinitionError, MetricError, check_samples};

/// One sample event used to build a metric stream entity.
pub struct SampleDecl {
    pub name: Identifier,
    pub annotations: Annotations,
    /// Fields carried alongside the generated `value` field.
    pub attributes: Vec<Field>,
}

/// Builds a metric stream entity with ordinary events and repeatable sample events.
pub struct MetricEntityBuilder {
    /// Schema path of the entity that owns the sample events.
    path: Path,
    /// Type of the generated `value` field on every sample event.
    value_type: DataType,
    /// Unit recorded in the metric definition for all samples.
    unit: Option<String>,
    /// Entity annotations retained alongside the generated metric definition.
    annotations: AnnotationsBuilder,
    /// Ordinary events included before the generated sample events.
    events: Vec<Event>,
    /// Fields shared by every generated sample event.
    attributes: Vec<Field>,
    /// Sample declarations in generated event order.
    samples: Vec<SampleDecl>,
}

impl MetricEntityBuilder {
    /// Begin a metric stream entity at `path` with the given sample value type.
    pub fn new(path: impl Into<Path>, value_type: DataType) -> Self {
        Self {
            path: path.into(),
            value_type,
            unit: None,
            annotations: AnnotationsBuilder::new(),
            events: Vec::new(),
            attributes: Vec::new(),
            samples: Vec::new(),
        }
    }

    /// Set the unit shared by all samples.
    pub fn with_unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Set entity annotations, preserving them alongside the metric constraint.
    pub fn with_annotations(mut self, annotations: Annotations) -> Self {
        self.annotations = AnnotationsBuilder::from_annotations(&annotations);
        self
    }

    /// Add an ordinary event without sample semantics.
    pub fn with_event(mut self, event: Event) -> Self {
        self.events.push(event);
        self
    }

    /// Add ordinary events without sample semantics.
    pub fn with_events(mut self, events: impl IntoIterator<Item = Event>) -> Self {
        self.events.extend(events);
        self
    }

    /// Add fields shared by every sample event, after its `value` field.
    pub fn with_attributes(mut self, attributes: impl IntoIterator<Item = Field>) -> Self {
        self.attributes.extend(attributes);
        self
    }

    /// Add a sample event.
    pub fn with_sample(mut self, sample: SampleDecl) -> Self {
        self.samples.push(sample);
        self
    }

    /// Add sample events in declaration order.
    pub fn with_samples(mut self, samples: impl IntoIterator<Item = SampleDecl>) -> Self {
        self.samples.extend(samples);
        self
    }

    /// Assemble and validate the metric stream entity.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid definition or value type, conflicting
    /// event or field names, invalid annotations, or serialization failure.
    pub fn build(self) -> Result<Entity, MetricEntityBuilderError> {
        let Self {
            path,
            value_type,
            unit,
            annotations,
            events,
            attributes,
            samples,
        } = self;
        let definition =
            MetricDefinition::new(samples.iter().map(|sample| sample.name.clone()), unit)?;
        let annotations = annotations
            .with_constraint(MetricDefinition::NAME, Some(definition.constraint_data()?))
            .build()?;
        let value = Identifier::try_new("value").unwrap();
        let mut names = HashSet::from([&value]);
        for field in &attributes {
            if !names.insert(field.name()) {
                return Err(MetricEntityBuilderError::CommonAttributeCollision {
                    name: field.name().clone(),
                });
            }
        }
        let value_annotations = match definition.unit() {
            Some(unit) => AnnotationsBuilder::new()
                .with_docs(format!("Sample value measured in `{unit}`."))
                .build()?,
            None => Annotations::default(),
        };
        let value_field = Field::new(value, value_type, value_annotations);
        let mut entity = EntityBuilder::new(path)
            .with_events(events)
            .with_annotations(annotations);
        for sample in samples {
            let event = EventBuilder::new(sample.name.clone(), Cardinality::Multi)
                .with_field(value_field.clone())
                .with_fields(attributes.iter().cloned())
                .with_fields(sample.attributes)
                .with_annotations(sample.annotations)
                .build()
                .map_err(|source| MetricEntityBuilderError::Sample {
                    name: sample.name,
                    source,
                })?;
            entity = entity.with_event(event);
        }

        let entity = entity.build()?;
        let mut errors = Vec::new();
        check_samples(&entity, &definition, &mut errors);
        if let Some(error) = errors.into_iter().next() {
            Err(MetricEntityBuilderError::Invalid(Box::new(error)))
        } else {
            Ok(entity)
        }
    }
}

/// A problem that prevents building a valid metric stream entity.
#[derive(Debug, Error)]
pub enum MetricEntityBuilderError {
    #[error(transparent)]
    Definition(#[from] MetricDefinitionError),
    #[error("common metric attribute `{name}` conflicts with another event field")]
    CommonAttributeCollision { name: Identifier },
    #[error("sample event \"{name}\": {source}")]
    Sample {
        name: Identifier,
        source: BuilderError,
    },
    #[error(transparent)]
    Build(#[from] BuilderError),
    #[error(transparent)]
    Serialize(#[from] serde_json::Error),
    #[error(transparent)]
    Invalid(Box<MetricError>),
}
