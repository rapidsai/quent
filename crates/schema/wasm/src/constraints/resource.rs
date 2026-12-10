// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_resource::{CapacityKind, Resource};
use quent_schema::{Annotations, DataType, Path};
use wasm_bindgen::prelude::*;

use crate::{EntityView, FsmStateView, RecordView, SchemaPath};

/// Whether a capacity measures occupancy or rate.
#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum ResourceCapacityKind {
    Occupancy = "occupancy",
    Rate = "rate",
}

/// A named resource capacity and whether it has a bound.
#[derive(Clone)]
#[wasm_bindgen(getter_with_clone)]
pub struct ResourceCapacity {
    /// The name identifying this capacity within the resource.
    #[wasm_bindgen(readonly)]
    pub name: String,
    /// Whether this capacity has a bound.
    #[wasm_bindgen(readonly)]
    pub bounded: bool,
    /// Whether the capacity measures occupancy or rate.
    #[wasm_bindgen(readonly)]
    pub kind: ResourceCapacityKind,
}

/// The capacities of a resource entity. A unit resource has no named
/// capacities.
#[wasm_bindgen]
pub struct ResourceDefinition {
    capacities: Vec<ResourceCapacity>,
}

/// Whether a record describes resource usage or capacity bounds.
#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum ResourceRecordKind {
    Usage = "usage",
    Bounds = "bounds",
}

/// The role of a resource record and the path of the resource it describes.
#[wasm_bindgen]
pub struct ResourceRecord {
    kind: ResourceRecordKind,
    resource: Path,
}

/// A state event field that refers to a resource, with the paths of the
/// resource and its usage record.
#[wasm_bindgen]
pub struct ResourceUsage {
    field: String,
    resource: Path,
    record: Path,
}

#[wasm_bindgen]
impl EntityView {
    /// The entity's resource definition, if present. Returns an error if the
    /// definition is invalid.
    #[wasm_bindgen(getter)]
    pub fn resource(&self) -> Result<Option<ResourceDefinition>, JsError> {
        match resource_annotation(self.inner().annotations(), self.inner().path())? {
            None => Ok(None),
            Some(Resource::Definition(capacities)) => Ok(Some(ResourceDefinition {
                capacities: capacities
                    .into_iter()
                    .map(|(name, capacity)| ResourceCapacity {
                        name: name.to_string(),
                        bounded: capacity.is_bounded(),
                        kind: match capacity.kind() {
                            CapacityKind::Occupancy => ResourceCapacityKind::Occupancy,
                            CapacityKind::Rate => ResourceCapacityKind::Rate,
                        },
                    })
                    .collect(),
            })),
            Some(_) => Err(JsError::new(&format!(
                "{}: expected a resource definition",
                self.inner().path()
            ))),
        }
    }
}

#[wasm_bindgen]
impl ResourceDefinition {
    /// Whether the resource has no named capacities.
    #[wasm_bindgen(getter, js_name = isUnit)]
    pub fn is_unit(&self) -> bool {
        self.capacities.is_empty()
    }

    /// The named capacities of this resource. A unit resource has an empty
    /// list.
    #[wasm_bindgen(getter)]
    pub fn capacities(&self) -> Vec<ResourceCapacity> {
        self.capacities.clone()
    }
}

#[wasm_bindgen]
impl ResourceRecord {
    /// Whether the record describes usage or bounds.
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> ResourceRecordKind {
        self.kind
    }

    /// The absolute path of the resource described by this record.
    #[wasm_bindgen(getter)]
    pub fn resource(&self) -> SchemaPath {
        SchemaPath(self.resource.clone())
    }
}

#[wasm_bindgen]
impl RecordView {
    /// The resource and role declared by this record, if present. Returns an
    /// error if the annotation is invalid.
    #[wasm_bindgen(getter)]
    pub fn resource(&self) -> Result<Option<ResourceRecord>, JsError> {
        let (kind, resource) =
            match resource_annotation(self.inner().annotations(), self.inner().path())? {
                None => return Ok(None),
                Some(Resource::Usage { resource }) => (ResourceRecordKind::Usage, resource),
                Some(Resource::Bounds { resource }) => (ResourceRecordKind::Bounds, resource),
                Some(Resource::Definition(_)) => {
                    return Err(JsError::new(&format!(
                        "{}: resource definition on a record",
                        self.inner().path()
                    )));
                }
            };
        Ok(Some(ResourceRecord { kind, resource }))
    }
}

#[wasm_bindgen]
impl FsmStateView {
    /// Resource usages referenced by this state's event fields. Returns an
    /// error if a referenced record cannot be resolved or its resource
    /// annotation is invalid.
    #[wasm_bindgen(getter)]
    pub fn usages(&self) -> Result<Vec<ResourceUsage>, JsError> {
        let mut usages = Vec::new();
        for field in self.event.inner().fields() {
            let Some(path) = reference_record(field.ty()) else {
                continue;
            };
            let record = self.event.entity.schema.record(path).ok_or_else(|| {
                JsError::new(&format!(
                    "{}.{}: unknown record {path}",
                    self.event.location(),
                    field.name()
                ))
            })?;
            if let Some(Resource::Usage { resource }) =
                resource_annotation(record.annotations(), path)?
            {
                usages.push(ResourceUsage {
                    field: field.name().to_string(),
                    resource,
                    record: path.clone(),
                });
            }
        }
        Ok(usages)
    }
}

#[wasm_bindgen]
impl ResourceUsage {
    /// The state event field that refers to the usage record.
    #[wasm_bindgen(getter)]
    pub fn field(&self) -> String {
        self.field.clone()
    }
    /// The absolute path of the resource being used.
    #[wasm_bindgen(getter)]
    pub fn resource(&self) -> SchemaPath {
        SchemaPath(self.resource.clone())
    }
    /// The absolute path of the record describing this usage.
    #[wasm_bindgen(getter)]
    pub fn record(&self) -> SchemaPath {
        SchemaPath(self.record.clone())
    }
}

fn resource_annotation(
    annotations: &Annotations,
    path: &Path,
) -> Result<Option<Resource>, JsError> {
    Resource::try_from_annotations(annotations)
        .map_err(|message| JsError::new(&format!("{path}: {}: {message}", Resource::NAME)))
}

/// Returns the record carried by an entity reference, including wrapped types.
fn reference_record(mut ty: &DataType) -> Option<&Path> {
    let mut on_reference = false;
    loop {
        match ty {
            DataType::Option(inner) | DataType::List(inner) => ty = inner,
            DataType::EntityRef {
                data: Some(data), ..
            } => {
                on_reference = true;
                ty = data;
            }
            DataType::Record(path) if on_reference => return Some(path),
            _ => return None,
        }
    }
}
