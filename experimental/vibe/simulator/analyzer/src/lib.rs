// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_analyzer::{EntityHandle, entity::Id};
use quent_query_engine_ui::OperatorFilter;
use quent_time::SpanNanoSec;
use rustc_hash::FxHashSet as HashSet;

mod data_flow;
mod domain;
mod error;
mod quantity;
mod query_bundle;
mod resource_timeline;
mod task;
mod ui;
#[cfg(not(target_arch = "wasm32"))]
mod viewer;

pub mod model;
pub mod schema;
pub mod view;

pub use quent_query_engine_analyzer::QueryEngineModel;

#[cfg(not(target_arch = "wasm32"))]
pub use crate::viewer::Viewer;
pub use crate::{task::Task, ui::SimulatorUiAnalyzer};

fn entity_span(entity: &impl EntityHandle) -> Result<SpanNanoSec, quent_time::TimeError> {
    SpanNanoSec::try_new(entity.earliest_timestamp(), entity.latest_timestamp())
}

fn operator_ids(filter: OperatorFilter) -> HashSet<Id<schema::Operator>> {
    filter.operator_ids.into_iter().map(Id::from).collect()
}

/// True when `operator_ids` is empty (no filter) or contains `task_operator_id`.
fn operator_matches(
    operator_ids: &HashSet<Id<schema::Operator>>,
    task_operator_id: Option<Id<schema::Operator>>,
) -> bool {
    operator_ids.is_empty() || task_operator_id.is_some_and(|id| operator_ids.contains(&id))
}
