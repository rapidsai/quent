// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_fsm::Fsm;
use wasm_bindgen::prelude::*;

use crate::{EntityView, EventCardinality, EventView};

/// An entity’s finite state machine, including its initial state and permitted
/// transitions.
#[wasm_bindgen]
pub struct FsmView {
    fsm: Fsm,
    owner: EntityView,
}

/// A permitted transition between two named states.
#[wasm_bindgen(getter_with_clone)]
pub struct FsmTransition {
    /// The name of the state the transition leaves.
    #[wasm_bindgen(readonly)]
    pub source: String,
    /// The name of the state the transition enters.
    #[wasm_bindgen(readonly)]
    pub target: String,
}

/// A state of an entity’s finite state machine, identified by its event name.
#[wasm_bindgen]
pub struct FsmStateView {
    pub(super) event: EventView,
    /// Whether the state has no outgoing transitions.
    #[wasm_bindgen(readonly, js_name = isFinal)]
    pub final_state: bool,
}

#[wasm_bindgen]
impl EntityView {
    /// The entity's finite state machine, if present.
    #[wasm_bindgen(getter)]
    pub fn fsm(&self) -> Option<FsmView> {
        Fsm::try_from_entity(self.inner())
            .expect("FSM was validated when opening the schema")
            .map(|fsm| FsmView {
                fsm,
                owner: self.clone(),
            })
    }
}

#[wasm_bindgen]
impl FsmView {
    /// The name of the state in which the machine starts.
    #[wasm_bindgen(getter, js_name = initialState)]
    pub fn initial_state(&self) -> String {
        self.fsm.initial_state().to_string()
    }

    /// The source and target states of each permitted transition.
    #[wasm_bindgen(getter)]
    pub fn transitions(&self) -> Vec<FsmTransition> {
        self.fsm
            .transitions()
            .iter()
            .map(|t| FsmTransition {
                source: t.source().to_string(),
                target: t.target().to_string(),
            })
            .collect()
    }

    /// States in the order of the entity's events.
    #[wasm_bindgen(getter)]
    pub fn states(&self) -> Vec<FsmStateView> {
        let final_states = self.fsm.final_states();
        self.owner
            .inner()
            .events()
            .enumerate()
            .map(|(index, event)| FsmStateView {
                event: self.owner.event_view(index),
                final_state: final_states.contains(event.name()),
            })
            .collect()
    }
}

#[wasm_bindgen]
impl FsmStateView {
    /// The event name identifying this state.
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.event.name()
    }

    /// How often an entity instance may emit the event for this state.
    #[wasm_bindgen(getter)]
    pub fn cardinality(&self) -> EventCardinality {
        self.event.cardinality()
    }
}
