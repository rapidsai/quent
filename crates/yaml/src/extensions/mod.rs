// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Statically composed extensions to the core YAML DSL.
//!
//! Here, an extension is built-in YAML syntax that does more than map one to
//! one to a core schema element. Elaborating an extension may generate schema
//! elements, attach one or more constraints, or both. The extension set is a
//! fixed part of this crate; there is no registration, discovery, dynamic
//! loading, or third-party plugin API.
//!
//! Core lowering enters the fixed extension set through [`Elaborator`] and
//! merges the returned schema values.

use quent_constraints::{Constraint, validate};
use quent_dag::{DagConstraint, DagRole};
use quent_fsm::FsmConstraint;
use quent_log::LogConstraint;
use quent_metric::MetricConstraint;
use quent_nvtx::NvtxConstraint;
use quent_os::OsConstraint;
use quent_ref_target::RefTargetConstraint;
use quent_ref_tree::RefTreeConstraint;
use quent_resource::{Resource, ResourceConstraint};
use quent_schema::builder::AnnotationsBuilder;
use quent_schema::{DataType, Entity, Field, Identifier, Path, Record, Schema};

use crate::ast::{self, AnnotationMap, Model, TypeExpr};
use crate::diag::{Diagnostic, Diagnostics};

pub(crate) mod dag;
pub(crate) mod fsm;
pub(crate) mod log;
pub(crate) mod metric;
pub(crate) mod nvtx;
pub(crate) mod os;
pub(crate) mod reference;
pub(crate) mod resource;

/// Elaborates built-in DSL forms into schema values.
pub(crate) struct Elaborator {
    resources: resource::Elaborator,
}

pub(crate) struct EntityElaboration {
    pub(crate) annotations: AnnotationsBuilder,
    pub(crate) records: Vec<Record>,
    pub(crate) event_context: EventContext,
}

pub(crate) struct ModelElaboration {
    pub(crate) entities: Vec<Entity>,
    pub(crate) records: Vec<Record>,
}

#[derive(Default)]
pub(crate) struct EventContext {
    resource_bounds_record: Option<Path>,
}

pub(crate) enum FieldContext<'a> {
    Event(&'a EventContext),
    Other,
}

pub(crate) enum FieldElaboration {
    NotHandled,
    Handled(Box<Field>),
    Rejected,
}

impl Elaborator {
    pub(crate) fn new(model: &Model, sink: &mut Diagnostics) -> Self {
        Self {
            resources: resource::Elaborator::new(model, sink),
        }
    }

    pub(crate) fn elaborate_model(
        &self,
        model: &Model,
        sink: &mut Diagnostics,
    ) -> ModelElaboration {
        let mut entities = Vec::new();
        let mut records = Vec::new();
        for (name, spec) in &model.fsms {
            if let Some((entity, generated)) = fsm::elaborate(name, spec, self, sink) {
                entities.push(entity);
                records.extend(generated);
            }
        }
        for (name, spec) in &model.logs {
            if let Some(entity) = log::elaborate(name, spec, self, sink) {
                entities.push(entity);
            }
        }
        for (name, spec) in &model.metrics {
            if let Some(entity) = metric::elaborate(name, spec, self, sink) {
                entities.push(entity);
            }
        }
        if let Some((entity, generated)) = nvtx::elaborate(model, sink) {
            records.extend(generated);
            entities.push(entity);
        }
        ModelElaboration { entities, records }
    }

    pub(crate) fn elaborate_schema_records(
        &self,
        records: &[Record],
        entities: &[Entity],
    ) -> Vec<Record> {
        os::referenced_records(records, entities)
    }

    pub(crate) fn elaborate_entity(
        &self,
        name: &str,
        id: Option<Identifier>,
        entity: &ast::Entity,
        annotations: AnnotationsBuilder,
        path: &str,
        sink: &mut Diagnostics,
    ) -> EntityElaboration {
        let mut elaboration = self.elaborate_entity_resource(
            name,
            id,
            entity.resource.as_ref(),
            annotations,
            path,
            sink,
        );
        elaboration.annotations =
            dag::attach_entity_role(elaboration.annotations, entity.dag.as_ref());
        elaboration
    }

    pub(super) fn elaborate_entity_resource(
        &self,
        name: &str,
        id: Option<Identifier>,
        resource: Option<&resource::ResourceDecl>,
        mut annotations: AnnotationsBuilder,
        path: &str,
        sink: &mut Diagnostics,
    ) -> EntityElaboration {
        let (records, bounds_record, constraint) = match (id, resource) {
            (Some(id), Some(resource)) => self.resources.elaborate(name, id, resource, path, sink),
            _ => (Vec::new(), None, None),
        };
        if let Some(data) = constraint {
            annotations = resource::attach_constraint(annotations, data);
        }
        EntityElaboration {
            annotations,
            records,
            event_context: EventContext {
                resource_bounds_record: bounds_record,
            },
        }
    }

    pub(crate) fn elaborate_field(
        &self,
        id: &Option<Identifier>,
        field: &ast::Field,
        context: FieldContext<'_>,
        path: &str,
        sink: &mut Diagnostics,
    ) -> FieldElaboration {
        let field = match field {
            ast::Field::DagRelation(relation) => {
                dag::elaborate_field(id.clone(), relation, path, sink)
            }
            ast::Field::ResourceBounds(marker) => {
                let FieldContext::Event(context) = context else {
                    sink.error(
                        path,
                        "`sets-resource-bounds` is only valid in a resource event attribute",
                        None,
                    );
                    return FieldElaboration::Rejected;
                };
                if !marker.sets_resource_bounds {
                    sink.error(path, "`sets-resource-bounds` must be `true`", None);
                    return FieldElaboration::Rejected;
                }
                resource::bounds_field(
                    id.clone(),
                    context.resource_bounds_record.as_ref(),
                    path,
                    sink,
                )
            }
            _ => return FieldElaboration::NotHandled,
        };
        match field {
            Some(field) => FieldElaboration::Handled(Box::new(field)),
            None => FieldElaboration::Rejected,
        }
    }

    pub(crate) fn elaborate_type(
        &self,
        expr: &TypeExpr,
        path: &str,
        sink: &mut Diagnostics,
    ) -> Option<DataType> {
        match expr {
            TypeExpr::Os(form) => Some(os::elaborate_type(form)),
            TypeExpr::Ref(form) => {
                reference::elaborate(&form.r#ref, form.data.as_deref(), false, path, self, sink)
            }
            TypeExpr::Scope(form) => reference::elaborate(
                &form.scope_ref,
                form.data.as_deref(),
                true,
                path,
                self,
                sink,
            ),
            TypeExpr::Uses(form) => resource::usage_ref(&form.uses, path, &self.resources, sink),
            _ => unreachable!("core type expressions are lowered by the core lowerer"),
        }
    }

    pub(crate) fn elaborate_annotations(
        &self,
        mut builder: AnnotationsBuilder,
        annotations: &AnnotationMap,
        path: &str,
        sink: &mut Diagnostics,
    ) -> AnnotationsBuilder {
        for (name, value) in annotations {
            let error = if name == FsmConstraint::NAME {
                Some("the FSM constraint is set from an `fsms:` block, not written directly")
            } else if name == DagRole::NAME {
                Some("the DAG constraint is set from a `dag:` declaration, not written directly")
            } else if name == Resource::NAME {
                Some(
                    "the resource constraint is set from a `resource:` block, not written directly",
                )
            } else if name == LogConstraint::NAME {
                Some("the log constraint is set from a `logs:` declaration, not written directly")
            } else if name == MetricConstraint::NAME {
                Some(
                    "the metric constraint is set from a `metrics:` declaration, not written directly",
                )
            } else if name == NvtxConstraint::NAME {
                Some(
                    "the NVTX constraint is set from `integrations.nvtx: true`, not written directly",
                )
            } else {
                None
            };
            if let Some(error) = error {
                sink.error(path, error, None);
            } else {
                builder = builder.with_constraint(name, value.clone());
            }
        }
        builder
    }
}

/// Validates the base schema and built-in constraints, returning warnings for unregistered constraints.
///
/// # Errors
///
/// Returns diagnostics for invalid declarations and violations of registered constraints.
pub fn validate_schema(
    schema: &Schema,
    source: Option<&str>,
) -> Result<Vec<Diagnostic>, Diagnostics> {
    let mut sink = Diagnostics::new(source);
    let report = validate::<(
        RefTargetConstraint,
        RefTreeConstraint,
        FsmConstraint,
        ResourceConstraint,
        OsConstraint,
        LogConstraint,
        MetricConstraint,
        DagConstraint,
        NvtxConstraint,
    )>(schema);
    if let Err(error) = report.base_constraints {
        for path in error.duplicate_type_paths {
            sink.error("", format!("duplicate type path `{path}`"), None);
        }
        for message in error.invalid_member_names {
            sink.error("", message, None);
        }
        for entity in error.entities_without_events {
            sink.error(
                &format!("entities.{entity}"),
                format!("entity `{entity}` declares no events"),
                Some("entities must declare at least one event".to_string()),
            );
        }
        for record in error.recursive_records {
            sink.error(
                &format!("records.{record}"),
                format!("record `{record}` is recursive"),
                Some(
                    "records cannot contain themselves, directly or through other records"
                        .to_string(),
                ),
            );
        }
        for reference in error.invalid_references {
            sink.error("", format!("unresolved reference: {reference}"), None);
        }
    }

    let (ref_target, ref_tree, fsm, resource, os, log, metric, dag, nvtx) = report.results;
    for result in [
        ref_target.map_err(|error| error.to_string()),
        ref_tree.map_err(|error| error.to_string()),
        fsm.map_err(|error| error.to_string()),
        resource.map_err(|error| error.to_string()),
        os.map_err(|error| error.to_string()),
        log.map_err(|error| error.to_string()),
        metric.map_err(|error| error.to_string()),
        dag.map_err(|error| error.to_string()),
        nvtx.map_err(|error| error.to_string()),
    ] {
        if let Err(error) = result {
            sink.error("", error, None);
        }
    }
    if sink.has_errors() {
        return Err(sink);
    }

    Ok(report
        .unregistered_constraints
        .into_iter()
        .map(|name| {
            sink.make(
                "",
                format!("constraint `{name}` has no registered validator"),
                Some("it is passed through without validation".to_string()),
            )
        })
        .collect())
}
