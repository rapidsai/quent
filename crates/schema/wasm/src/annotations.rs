// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_schema::{Annotations, Constraint, schema::metadata::Metadata};
use wasm_bindgen::prelude::*;

/// Documentation and opaque annotation entries in declaration order.
#[wasm_bindgen]
pub struct AnnotationsView(pub(crate) Annotations);

/// A present annotation may have no data or an empty string.
#[wasm_bindgen(getter_with_clone)]
pub struct AnnotationEntry {
    #[wasm_bindgen(readonly)]
    pub name: String,
    #[wasm_bindgen(readonly)]
    pub data: Option<String>,
}

#[wasm_bindgen]
impl AnnotationsView {
    #[wasm_bindgen(getter)]
    pub fn docs(&self) -> Option<String> {
        self.0.docs().map(str::to_owned)
    }

    #[wasm_bindgen(getter)]
    pub fn constraints(&self) -> Vec<AnnotationEntry> {
        self.0.constraints().map(AnnotationEntry::from).collect()
    }

    pub fn constraint(&self, name: &str) -> Option<AnnotationEntry> {
        self.0.constraint(name).map(AnnotationEntry::from)
    }

    #[wasm_bindgen(getter)]
    pub fn metadata(&self) -> Vec<AnnotationEntry> {
        self.0
            .metadata_entries()
            .map(AnnotationEntry::from)
            .collect()
    }

    #[wasm_bindgen(js_name = metadataEntry)]
    pub fn metadata_entry(&self, name: &str) -> Option<AnnotationEntry> {
        self.0.metadata(name).map(AnnotationEntry::from)
    }
}

impl From<&Constraint> for AnnotationEntry {
    fn from(entry: &Constraint) -> Self {
        Self {
            name: entry.name().into(),
            data: entry.data().map(str::to_owned),
        }
    }
}

impl From<&Metadata> for AnnotationEntry {
    fn from(entry: &Metadata) -> Self {
        Self {
            name: entry.name().into(),
            data: entry.data().map(str::to_owned),
        }
    }
}
