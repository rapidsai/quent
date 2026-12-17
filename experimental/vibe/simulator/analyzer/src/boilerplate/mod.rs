// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Maps simulator events to query engine concepts and UI data.

// TODO(johanpel): Generate this module from schema metadata. See
// https://github.com/rapidsai/quent/issues/288.

use crate::schema;
use quent_analyzer::entity::Id;
use quent_dynamic_attributes::DynamicAttribute;
use quent_query_engine_analyzer::{self as domain, AnalyzerResult};
use quent_query_engine_ui as query_engine_ui;
use quent_time::{TimeUnixNanoSec, span::SpanUnixNanoSec, try_to_secs_relative};

mod engine;
mod operator;
mod plan;
mod port;
mod query;
mod task;
mod worker;

pub(crate) use engine::{engine_custom_attributes, engine_to_ui};
pub(crate) use operator::{operator, operator_to_ui};
pub(crate) use plan::{plan, plan_edges, plan_to_ui};
pub(crate) use port::{port, port_to_ui};
pub(crate) use query::query_to_ui;
pub use task::Task;
pub(crate) use task::claims;
pub(crate) use worker::worker_to_ui;
