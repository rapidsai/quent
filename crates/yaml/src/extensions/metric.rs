// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Metric stream forms and their schema elaboration.

use indexmap::IndexMap;
use quent_metric::{MetricEntityBuilder, MetricEntityBuilderError, SampleDecl};
use quent_schema::Entity;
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
    let mut builder = MetricEntityBuilder::new(id, value_type).with_events(events);
    if let Some(unit) = &spec.unit {
        builder = builder.with_unit(unit.clone());
    }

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
        builder = builder.with_sample(SampleDecl {
            name,
            annotations,
            attributes,
        });
    }

    let annotations = annotations_builder(
        &spec.doc,
        &spec.constraints,
        &spec.metadata,
        extensions,
        &path,
        sink,
    )
    .build();
    let annotations = build_or_diagnose(annotations, &path, sink)?;
    match builder.with_annotations(annotations).build() {
        Ok(entity) => Some(entity),
        Err(MetricEntityBuilderError::Definition(error)) => {
            sink.error(&format!("{path}.samples"), error.to_string(), None);
            None
        }
        Err(MetricEntityBuilderError::Sample { name, source }) => {
            sink.error(&format!("{path}.samples.{name}"), source.to_string(), None);
            None
        }
        Err(error) => {
            sink.error(&path, error.to_string(), None);
            None
        }
    }
}
