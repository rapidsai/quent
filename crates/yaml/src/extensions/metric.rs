// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Metric stream forms and their schema elaboration.

use indexmap::IndexMap;
use quent_metric::MetricDefinition;
use quent_schema::{
    Annotations, Cardinality, Entity, Field, Identifier,
    builder::{EntityBuilder, EventBuilder},
};
use serde::Deserialize;

use crate::ast::{self, AnnotationMap};
use crate::diag::Diagnostics;
use crate::extensions::{Elaborator, EventContext};
use crate::lower::{
    annotations_builder, build_or_diagnose, event_fields, event_of, ident, type_decl_ident, type_of,
};

/// A metric stream with a shared value type and named sample events.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MetricSpec {
    #[serde(default)]
    doc: Option<String>,
    #[serde(default)]
    constraints: AnnotationMap,
    #[serde(default)]
    metadata: AnnotationMap,
    #[serde(default)]
    events: IndexMap<String, ast::Event>,
    r#type: ast::TypeExpr,
    unit: Option<String>,
    samples: IndexMap<String, SampleSpec>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleSpec {
    #[serde(default)]
    doc: Option<String>,
    #[serde(default)]
    constraints: AnnotationMap,
    #[serde(default)]
    metadata: AnnotationMap,
    #[serde(default)]
    attributes: IndexMap<String, ast::Field>,
}

/// Elaborate a `metrics:` declaration into an entity with repeatable sample events.
pub(crate) fn elaborate(
    name: &str,
    spec: &MetricSpec,
    extensions: &Elaborator,
    sink: &mut Diagnostics,
) -> Option<Entity> {
    let path = format!("metrics.{name}");
    let id = type_decl_ident(name, "metrics", sink)?;
    let value_type = type_of(&spec.r#type, &format!("{path}.type"), extensions, sink)?;
    let context = EventContext::default();
    let events = spec
        .events
        .iter()
        .filter_map(|(name, event)| event_of(name, event, &path, &context, extensions, sink));
    let mut entity = EntityBuilder::new(id).with_events(events);
    let mut names = Vec::with_capacity(spec.samples.len());
    let value = Identifier::try_new("value").unwrap();

    for (name, sample) in &spec.samples {
        let path = format!("{path}.samples.{name}");
        let name = ident(name, &path, sink)?;
        let attributes = event_fields(
            &sample.attributes,
            &format!("{path}.attributes"),
            &context,
            extensions,
            sink,
        );
        let annotations = annotations_builder(
            &sample.doc,
            &sample.constraints,
            &sample.metadata,
            extensions,
            &path,
            sink,
        );
        let annotations = build_or_diagnose(annotations.build(), &path, sink)?;
        let event = EventBuilder::new(name.clone(), Cardinality::Multi)
            .with_field(Field::new(
                value.clone(),
                value_type.clone(),
                Annotations::default(),
            ))
            .with_fields(attributes)
            .with_annotations(annotations)
            .build();
        entity = entity.with_event(build_or_diagnose(event, &path, sink)?);
        names.push(name);
    }

    let definition = match MetricDefinition::new(names, spec.unit.clone()) {
        Ok(definition) => definition,
        Err(error) => {
            sink.error(&format!("{path}.samples"), error.to_string(), None);
            return None;
        }
    };
    let data = match definition.constraint_data() {
        Ok(data) => data,
        Err(error) => {
            sink.error(&path, error.to_string(), None);
            return None;
        }
    };
    let annotations = annotations_builder(
        &spec.doc,
        &spec.constraints,
        &spec.metadata,
        extensions,
        &path,
        sink,
    )
    .with_constraint(MetricDefinition::NAME, Some(data))
    .build();
    let annotations = build_or_diagnose(annotations, &path, sink)?;
    build_or_diagnose(entity.with_annotations(annotations).build(), &path, sink)
}
