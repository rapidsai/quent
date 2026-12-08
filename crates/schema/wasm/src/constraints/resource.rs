// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_resource::{CapacityKind, Resource};
use quent_schema::{Annotations, DataType, Path};
use wasm_bindgen::prelude::*;

use crate::{EntityView, RecordView, SchemaPath, StateView};

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum ResourceCapacityKind {
    Occupancy = "occupancy",
    Rate = "rate",
}

#[derive(Clone)]
#[wasm_bindgen(getter_with_clone)]
pub struct CapacityView {
    #[wasm_bindgen(readonly)]
    pub name: String,
    #[wasm_bindgen(readonly)]
    pub bounded: bool,
    #[wasm_bindgen(readonly)]
    pub kind: ResourceCapacityKind,
}

#[wasm_bindgen]
pub struct ResourceView {
    capacities: Vec<CapacityView>,
}

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum ResourceRecordKind {
    Usage = "usage",
    Bounds = "bounds",
}

#[wasm_bindgen]
pub struct ResourceRecordView {
    kind: ResourceRecordKind,
    resource: Path,
}

#[wasm_bindgen]
pub struct ResourceUsageView {
    field: String,
    resource: Path,
    record: Path,
}

#[wasm_bindgen]
impl EntityView {
    #[wasm_bindgen(getter)]
    pub fn resource(&self) -> Result<Option<ResourceView>, JsError> {
        match resource_annotation(self.inner().annotations(), &self.path)? {
            None => Ok(None),
            Some(Resource::Definition(capacities)) => Ok(Some(ResourceView {
                capacities: capacities
                    .into_iter()
                    .map(|(name, capacity)| CapacityView {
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
                self.path
            ))),
        }
    }
}

#[wasm_bindgen]
impl ResourceView {
    #[wasm_bindgen(getter, js_name = isUnit)]
    pub fn is_unit(&self) -> bool {
        self.capacities.is_empty()
    }

    #[wasm_bindgen(getter)]
    pub fn capacities(&self) -> Vec<CapacityView> {
        self.capacities.clone()
    }
}

#[wasm_bindgen]
impl ResourceRecordView {
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> ResourceRecordKind {
        self.kind
    }

    #[wasm_bindgen(getter)]
    pub fn resource(&self) -> SchemaPath {
        SchemaPath(self.resource.clone())
    }
}

#[wasm_bindgen]
impl RecordView {
    #[wasm_bindgen(getter)]
    pub fn resource(&self) -> Result<Option<ResourceRecordView>, JsError> {
        let (kind, resource) = match resource_annotation(self.0.annotations(), self.0.path())? {
            None => return Ok(None),
            Some(Resource::Usage { resource }) => (ResourceRecordKind::Usage, resource),
            Some(Resource::Bounds { resource }) => (ResourceRecordKind::Bounds, resource),
            Some(Resource::Definition(_)) => {
                return Err(JsError::new(&format!(
                    "{}: resource definition on a record",
                    self.0.path()
                )));
            }
        };
        Ok(Some(ResourceRecordView { kind, resource }))
    }
}

#[wasm_bindgen]
impl StateView {
    #[wasm_bindgen(getter)]
    pub fn usages(&self) -> Result<Vec<ResourceUsageView>, JsError> {
        let mut usages = Vec::new();
        for field in self.event.event.fields() {
            let Some(path) = reference_record(field.ty()) else {
                continue;
            };
            let record = self.schema.record(path).ok_or_else(|| {
                JsError::new(&format!(
                    "{}.{}: unknown record {path}",
                    self.event.location,
                    field.name()
                ))
            })?;
            if let Some(Resource::Usage { resource }) =
                resource_annotation(record.annotations(), path)?
            {
                usages.push(ResourceUsageView {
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
impl ResourceUsageView {
    #[wasm_bindgen(getter)]
    pub fn field(&self) -> String {
        self.field.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn resource(&self) -> SchemaPath {
        SchemaPath(self.resource.clone())
    }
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
