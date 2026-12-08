// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_metric::MetricDefinition;
use wasm_bindgen::prelude::*;

use crate::EntityView;

#[wasm_bindgen]
pub struct MetricView(MetricDefinition);

#[wasm_bindgen]
impl EntityView {
    #[wasm_bindgen(getter)]
    pub fn metric(&self) -> Result<Option<MetricView>, JsError> {
        MetricDefinition::from_entity(self.inner())
            .transpose()
            .map(|metric| metric.map(MetricView))
            .map_err(|error| {
                JsError::new(&format!(
                    "{}: {}: {error}",
                    self.path,
                    MetricDefinition::NAME
                ))
            })
    }
}

#[wasm_bindgen]
impl MetricView {
    /// Sample event names. Each sample event's value field declares its numeric type.
    #[wasm_bindgen(getter)]
    pub fn samples(&self) -> Vec<String> {
        self.0.samples().map(ToString::to_string).collect()
    }

    #[wasm_bindgen(getter)]
    pub fn unit(&self) -> Option<String> {
        self.0.unit().map(str::to_owned)
    }
}
