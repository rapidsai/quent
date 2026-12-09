// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_log::LogDefinition;
use wasm_bindgen::prelude::*;

use crate::EntityView;

/// The severity levels of a log entity, identified by event name.
#[wasm_bindgen]
pub struct LogView(LogDefinition);

#[wasm_bindgen]
impl EntityView {
    /// The entity's log definition, if present. Returns an error if the
    /// definition is invalid.
    #[wasm_bindgen(getter)]
    pub fn log(&self) -> Result<Option<LogView>, JsError> {
        LogDefinition::from_entity(self.inner())
            .transpose()
            .map(|log| log.map(LogView))
            .map_err(|error| {
                JsError::new(&format!(
                    "{}: {}: {error}",
                    self.inner().path(),
                    LogDefinition::NAME
                ))
            })
    }
}

#[wasm_bindgen]
impl LogView {
    /// Event names in increasing severity rank, starting at rank zero.
    #[wasm_bindgen(getter)]
    pub fn levels(&self) -> Vec<String> {
        self.0
            .levels()
            .map(|level| level.name().to_string())
            .collect()
    }
}
