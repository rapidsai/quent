// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Temporary analyzed types for generated schema entities.

// TODO(johanpel): Generate this module from schema metadata. See
// https://github.com/rapidsai/quent/issues/288.

use std::ops::Deref;

use crate::schema;
use quent_analyzer::{
    EntityHandle,
    entity::{Id, native::NativeEntity},
};
use quent_dynamic_attributes::DynamicAttribute;
use quent_query_engine_analyzer::{AnalyzerResult, OperatorEntity, PlanEntity, PortEntity};
use quent_query_engine_ui as query_engine_ui;
use quent_time::{TimeUnixNanoSec, span::SpanUnixNanoSec, try_to_secs_relative};

mod engine;
mod operator;
mod plan;
mod port;
mod query;
mod task;
mod worker;

pub use engine::Engine;
pub(crate) use engine::{engine_custom_attributes, engine_to_ui};
pub use operator::Operator;
pub(crate) use operator::operator_to_ui;
pub use plan::Plan;
pub(crate) use plan::plan_to_ui;
pub use port::Port;
pub(crate) use port::port_to_ui;
pub use query::Query;
pub(crate) use query::query_to_ui;
pub use task::Task;
pub(crate) use task::claims;
pub use worker::Worker;
pub(crate) use worker::worker_to_ui;

/// A simulator-owned wrapper for a stored entity handle.
///
/// The wrapper provides a local type for query-engine trait implementations
/// when the handle type comes from another crate.
#[derive(Clone, Copy, Debug)]
pub struct QueryEngineEntity<H>(H);

impl<H> From<H> for QueryEngineEntity<H> {
    fn from(handle: H) -> Self {
        Self(handle)
    }
}

impl<H> Deref for QueryEngineEntity<H> {
    type Target = H;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

macro_rules! forward_entity_handle {
    ([$($generics:tt)*] $entity:ty => $target:ty) => {
        impl $($generics)* EntityHandle for $entity {
            type Entity = <$target as EntityHandle>::Entity;

            fn id(&self) -> Id<Self::Entity> {
                self.deref().id()
            }

            fn earliest_timestamp(&self) -> TimeUnixNanoSec {
                self.deref().earliest_timestamp()
            }

            fn latest_timestamp(&self) -> TimeUnixNanoSec {
                self.deref().latest_timestamp()
            }

            fn num_events(&self) -> std::num::NonZeroUsize {
                self.deref().num_events()
            }

            fn type_name() -> &'static str {
                <$target as EntityHandle>::type_name()
            }
        }
    };
}

forward_entity_handle!([<H: EntityHandle>] QueryEngineEntity<H> => H);
forward_entity_handle!([<H: EntityHandle>] Operator<H> => H);
forward_entity_handle!([<'a>] Task<'a> => NativeEntity<schema::Task>);

pub(crate) fn validate_fsm(fsm: &impl quent_analyzer::fsm::FsmHandle) -> AnalyzerResult<()> {
    use quent_query_engine_analyzer::AnalyzerError;

    let id = fsm.id().uuid();
    if id.is_nil() {
        return Err(AnalyzerError::Validation("fsm id cannot be nil".to_owned()));
    }
    if !fsm.is_valid() {
        return Err(AnalyzerError::Validation(format!(
            "FSM {id} has an invalid or incomplete transition sequence",
        )));
    }
    Ok(())
}
