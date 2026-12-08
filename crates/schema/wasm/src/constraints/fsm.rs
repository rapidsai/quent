// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::rc::Rc;

use quent_fsm::Fsm;
use quent_schema::Schema;
use wasm_bindgen::prelude::*;

use crate::{EntityView, EventCardinality, EventView};

#[wasm_bindgen]
pub struct FsmView {
    fsm: Fsm,
    owner: EntityView,
}

#[wasm_bindgen(getter_with_clone)]
pub struct TransitionView {
    #[wasm_bindgen(readonly)]
    pub source: String,
    #[wasm_bindgen(readonly)]
    pub target: String,
}

#[wasm_bindgen]
pub struct StateView {
    pub(super) schema: Rc<Schema>,
    pub(super) event: EventView,
    #[wasm_bindgen(readonly, js_name = isFinal)]
    pub final_state: bool,
}

#[wasm_bindgen]
impl EntityView {
    #[wasm_bindgen(getter)]
    pub fn fsm(&self) -> Result<Option<FsmView>, JsError> {
        Ok(Fsm::try_from_entity(self.inner())?.map(|fsm| FsmView {
            fsm,
            owner: self.clone(),
        }))
    }
}

#[wasm_bindgen]
impl FsmView {
    #[wasm_bindgen(getter, js_name = initialState)]
    pub fn initial_state(&self) -> String {
        self.fsm.initial_state().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn transitions(&self) -> Vec<TransitionView> {
        self.fsm
            .transitions()
            .iter()
            .map(|t| TransitionView {
                source: t.source().to_string(),
                target: t.target().to_string(),
            })
            .collect()
    }

    #[wasm_bindgen(getter)]
    pub fn states(&self) -> Vec<StateView> {
        self.owner
            .inner()
            .events()
            .map(|event| StateView {
                schema: self.owner.schema.clone(),
                event: self.owner.event_view(event),
                final_state: self.fsm.is_final_state(event.name()),
            })
            .collect()
    }
}

#[wasm_bindgen]
impl StateView {
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.event.name()
    }

    #[wasm_bindgen(getter)]
    pub fn cardinality(&self) -> EventCardinality {
        self.event.cardinality()
    }
}
