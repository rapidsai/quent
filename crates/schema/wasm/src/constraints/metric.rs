// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use wasm_bindgen::prelude::*;

use crate::EntityView;

/// The sample events of a metric and their optional measurement unit.
#[wasm_bindgen]
pub struct MetricDefinition(quent_metric::MetricDefinition);

#[wasm_bindgen]
impl EntityView {
    /// The entity's metric definition, if present. Returns an error if the
    /// definition is invalid.
    #[wasm_bindgen(getter)]
    pub fn metric(&self) -> Result<Option<MetricDefinition>, JsError> {
        quent_metric::MetricDefinition::from_entity(self.inner())
            .transpose()
            .map(|metric| metric.map(MetricDefinition))
            .map_err(|error| {
                JsError::new(&format!(
                    "{}: {}: {error}",
                    self.inner().path(),
                    quent_metric::MetricDefinition::NAME
                ))
            })
    }
}

#[wasm_bindgen]
impl MetricDefinition {
    /// Sample event names. Each sample event's value field declares its numeric
    /// type.
    #[wasm_bindgen(getter)]
    pub fn samples(&self) -> Vec<String> {
        self.0.samples().map(ToString::to_string).collect()
    }

    /// The measurement unit shared by the samples, if specified.
    #[wasm_bindgen(getter)]
    pub fn unit(&self) -> Option<String> {
        self.0.unit().map(str::to_owned)
    }
}
