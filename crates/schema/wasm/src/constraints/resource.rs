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
    /// The entity's resource definition, if present.
    #[wasm_bindgen(getter)]
    pub fn resource(&self) -> Option<ResourceDefinition> {
        match resource_annotation(self.inner().annotations())? {
            Resource::Definition(capacities) => Some(ResourceDefinition {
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
            }),
            _ => unreachable!("resource definition was validated on the entity"),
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
    /// The resource and role declared by this record, if present.
    #[wasm_bindgen(getter)]
    pub fn resource(&self) -> Option<ResourceRecord> {
        let (kind, resource) = match resource_annotation(self.inner().annotations())? {
            Resource::Usage { resource } => (ResourceRecordKind::Usage, resource),
            Resource::Bounds { resource } => (ResourceRecordKind::Bounds, resource),
            Resource::Definition(_) => unreachable!("resource role was validated on the record"),
        };
        Some(ResourceRecord { kind, resource })
    }
}

#[wasm_bindgen]
impl FsmStateView {
    /// Resource usages referenced by this state's event fields.
    #[wasm_bindgen(getter)]
    pub fn usages(&self) -> Vec<ResourceUsage> {
        let mut usages = Vec::new();
        for field in self.event.inner().fields() {
            let Some(path) = reference_record(field.ty()) else {
                continue;
            };
            let record = self
                .event
                .entity
                .schema
                .record(path)
                .expect("record reference was validated when opening the schema");
            if let Some(Resource::Usage { resource }) = resource_annotation(record.annotations()) {
                usages.push(ResourceUsage {
                    field: field.name().to_string(),
                    resource,
                    record: path.clone(),
                });
            }
        }
        usages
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

fn resource_annotation(annotations: &Annotations) -> Option<Resource> {
    Resource::try_from_annotations(annotations)
        .expect("resource annotation was validated when opening the schema")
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
