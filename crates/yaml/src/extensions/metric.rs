// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Metric stream forms and their schema elaboration.

use std::collections::BTreeMap;

use quent_metric::{
    MetricEntityBuilder, MetricEntityBuilderError, SampleDecl, is_sample_value_type,
};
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
    #[serde(default, deserialize_with = "ast::deserialize_unique_string_map")]
    constraints: AnnotationMap,
    #[serde(default, deserialize_with = "ast::deserialize_unique_string_map")]
    metadata: AnnotationMap,
    #[serde(default, deserialize_with = "ast::deserialize_unique_string_map")]
    events: BTreeMap<String, ast::Event>,
    r#type: ast::TypeExpr,
    unit: Option<String>,
    #[serde(default)]
    attributes: Vec<ast::NamedField>,
    #[serde(deserialize_with = "ast::deserialize_unique_string_map")]
    samples: BTreeMap<String, SampleSpec>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleSpec {
    #[serde(default)]
    doc: Option<String>,
    #[serde(default, deserialize_with = "ast::deserialize_unique_string_map")]
    constraints: AnnotationMap,
    #[serde(default, deserialize_with = "ast::deserialize_unique_string_map")]
    metadata: AnnotationMap,
    #[serde(default)]
    attributes: Vec<ast::NamedField>,
}

/// Elaborate a `metrics:` declaration into an entity with repeatable sample events.
pub(crate) fn elaborate(
    name: &str,
    spec: &MetricSpec,
    extensions: &Elaborator,
    sink: &mut Diagnostics,
) -> Option<Entity> {
    // Track diagnostics from this stream separately from earlier declarations.
    let path = format!("metrics.{name}");
    let initial_errors = sink.iter().count();

    // Check the entity name, value type, and annotations independently.
    let id = type_decl_ident(name, "metrics", sink);
    let type_path = format!("{path}.type");
    let value_type = type_of(&spec.r#type, &type_path, extensions, sink).filter(|ty| {
        let supported = is_sample_value_type(ty);
        if !supported {
            sink.error(
                &type_path,
                "metric stream `type` must be a numeric scalar",
                None,
            );
        }
        supported
    });
    let annotations = annotations_builder(
        &spec.doc,
        &spec.constraints,
        &spec.metadata,
        extensions,
        &path,
        sink,
    )
    .build();
    let annotations = build_or_diagnose(annotations, &path, sink);

    // Lower ordinary events through the same path as other YAML entities.
    let context = EventContext::default();
    let events = spec
        .events
        .iter()
        .filter_map(|(name, event)| event_of(name, event, &path, &context, extensions, sink))
        .collect::<Vec<_>>();

    // Lower shared attributes for the generated sample events.
    let attributes = event_fields(
        &spec.attributes,
        &format!("{path}.attributes"),
        &context,
        extensions,
        sink,
    );

    // Check each sample event's name, attributes, and annotations independently.
    let mut samples = Vec::with_capacity(spec.samples.len());
    for (name, sample) in &spec.samples {
        let path = format!("{path}.samples.{name}");
        let name = ident(name, &path, sink);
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
        let annotations = build_or_diagnose(annotations.build(), &path, sink);
        if let (Some(name), Some(annotations)) = (name, annotations) {
            samples.push(SampleDecl {
                name,
                annotations,
                attributes,
            });
        }
    }

    // Skip assembly if lowering failed to avoid errors caused by incomplete input.
    if sink.iter().count() != initial_errors {
        return None;
    }

    // Pass the lowered declaration to the builder to generate the sample events.
    let mut builder = MetricEntityBuilder::new(id?, value_type?)
        .with_annotations(annotations?)
        .with_events(events)
        .with_attributes(attributes)
        .with_samples(samples);
    if let Some(unit) = &spec.unit {
        builder = builder.with_unit(unit.clone());
    }

    // Attach each builder error to the most specific YAML path available.
    match builder.build() {
        Ok(entity) => Some(entity),
        Err(MetricEntityBuilderError::Definition(error)) => {
            sink.error(&format!("{path}.samples"), error.to_string(), None);
            None
        }
        Err(error @ MetricEntityBuilderError::CommonAttributeCollision { .. }) => {
            sink.error(&format!("{path}.attributes"), error.to_string(), None);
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
