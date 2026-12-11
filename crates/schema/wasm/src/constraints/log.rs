// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use wasm_bindgen::prelude::*;

use crate::EntityView;

/// The severity levels of a log entity, identified by event name.
#[wasm_bindgen]
pub struct LogDefinition(quent_log::LogDefinition);

#[wasm_bindgen]
impl EntityView {
    /// The entity's log definition, if present.
    #[wasm_bindgen(getter)]
    pub fn log(&self) -> Option<LogDefinition> {
        quent_log::LogDefinition::from_entity(self.inner())
            .transpose()
            .expect("log definition was validated when opening the schema")
            .map(LogDefinition)
    }
}

#[wasm_bindgen]
impl LogDefinition {
    /// Event names in increasing severity rank, starting at rank zero.
    #[wasm_bindgen(getter)]
    pub fn levels(&self) -> Vec<String> {
        self.0
            .levels()
            .map(|level| level.name().to_string())
            .collect()
    }
}
