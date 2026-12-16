// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Analyzes raw events to produce useful performance insights.
//!
//! General analyzer TODOs for post-PoC:
//!
//! - Arrow-fication of the data. Right now, everything is deserialized into
//!   Rust native types. It's subjectively easier for now to capture modeling
//!   rules but when queries become more complicated, more run-time defined and
//!   interactive, it's most likely best to move this to a query engine in order
//!   to get better performance and scalability without too much engineering
//!   investment. Prior art used DataFusion.
//!
//! - Timeseries databases like InfluxDB have the ability to do various things
//!   like time binned aggregations etc. as well. How modeling rules and
//!   validation can be expressed in such frameworks is to be investigated.

use std::collections::HashSet;

use quent_analyzer::{
    EntityHandle,
    entity::{EntityStore, Id},
    events::EntityMarker,
};
use quent_query_engine_ui as qe_ui;
use quent_time::{TimeUnixNanoSec, span::SpanUnixNanoSec};
use uuid::Uuid;

mod error;
pub use error::AnalyzerError;

pub type AnalyzerResult<T> = Result<T, AnalyzerError>;

pub mod plan_tree;

// UI related mods
pub mod entities;
pub mod ui;

/// Read-only analyzer API for an engine entity.
pub trait EngineEntity {
    fn to_ui(&self) -> AnalyzerResult<qe_ui::Engine>;
}

/// Read-only analyzer API for a worker entity.
pub trait WorkerEntity {
    fn to_ui(&self, epoch: TimeUnixNanoSec) -> qe_ui::Worker;
}

/// Read-only analyzer API for a query entity.
pub trait QueryEntity {
    fn to_ui(&self) -> AnalyzerResult<qe_ui::Query>;
}

/// Read-only analyzer API for a plan entity.
pub trait PlanEntity {
    fn parent_query_id(&self) -> Option<Uuid>;
    fn parent_plan_id(&self) -> Option<Uuid>;
    fn worker_id(&self) -> Option<Uuid>;
    fn edges(&self) -> impl Iterator<Item = (Uuid, Uuid)> + '_;
    fn to_ui(&self) -> qe_ui::Plan;
}

/// Read-only analyzer API for an operator entity.
pub trait OperatorEntity {
    fn plan_id(&self) -> Option<Uuid>;
    fn parent_operator_ids(&self) -> impl ExactSizeIterator<Item = Uuid> + '_;
    fn active_span(&self) -> Option<SpanUnixNanoSec>;
    fn operator_type_name(&self) -> Option<&str>;
    fn to_ui(&self, epoch: TimeUnixNanoSec) -> qe_ui::Operator;
}

/// Read-only analyzer API for a port entity.
pub trait PortEntity {
    fn operator_id(&self) -> Option<Uuid>;
    fn to_ui(&self, epoch: TimeUnixNanoSec) -> qe_ui::Port;
}

/// Provides query-engine relationships over typed entity stores.
pub trait QueryEngineModel<'store>:
    'store
    + EntityStore<Self::EngineMarker, Error = AnalyzerError, Handle<'store>: EngineEntity>
    + EntityStore<Self::QueryMarker, Error = AnalyzerError, Handle<'store>: QueryEntity>
    + EntityStore<Self::WorkerMarker, Error = AnalyzerError, Handle<'store>: WorkerEntity>
    + EntityStore<Self::PlanMarker, Error = AnalyzerError, Handle<'store>: PlanEntity>
    + EntityStore<Self::OperatorMarker, Error = AnalyzerError, Handle<'store>: OperatorEntity>
    + EntityStore<Self::PortMarker, Error = AnalyzerError, Handle<'store>: PortEntity>
{
    type EngineMarker: EntityMarker;
    type QueryMarker: EntityMarker;
    type WorkerMarker: EntityMarker;
    type PlanMarker: EntityMarker;
    type OperatorMarker: EntityMarker;
    type PortMarker: EntityMarker;

    /// Looks up an entity by its typed ID.
    ///
    /// # Errors
    ///
    /// Returns [`AnalyzerError::InvalidId`] if absent, or propagates the store's
    /// lookup error.
    fn lookup<E>(
        &'store self,
        id: impl Into<Id<E>>,
    ) -> AnalyzerResult<<Self as EntityStore<E>>::Handle<'store>>
    where
        E: EntityMarker,
        Self: EntityStore<E, Error = AnalyzerError>,
    {
        let id = id.into();
        let uuid = id.uuid();
        <Self as EntityStore<E>>::entity(self, id)?.ok_or(AnalyzerError::InvalidId(uuid))
    }

    /// Iterates over handles of the selected entity type.
    fn iter<E>(
        &'store self,
    ) -> AnalyzerResult<impl Iterator<Item = <Self as EntityStore<E>>::Handle<'store>>>
    where
        E: EntityMarker,
        Self: EntityStore<E, Error = AnalyzerError>,
    {
        <Self as EntityStore<E>>::entities(self)
    }

    fn engine(
        &'store self,
    ) -> AnalyzerResult<<Self as EntityStore<Self::EngineMarker>>::Handle<'store>>;

    fn queries(
        &'store self,
    ) -> AnalyzerResult<
        impl Iterator<Item = <Self as EntityStore<Self::QueryMarker>>::Handle<'store>>,
    > {
        self.iter::<Self::QueryMarker>()
    }

    // Query-related functions.

    /// Return an iterator over all plans of a query.
    fn query_plans(
        &'store self,
        query_id: Uuid,
    ) -> AnalyzerResult<impl Iterator<Item = <Self as EntityStore<Self::PlanMarker>>::Handle<'store>>>
    {
        Ok(self
            .plan_tree(query_id)?
            .iter()
            .map(|p| self.lookup::<Self::PlanMarker>(p.id))
            .collect::<AnalyzerResult<Vec<_>>>()?
            .into_iter())
    }

    /// Return an iterator over all workers that contributed to a query.
    fn query_workers(
        &'store self,
        query_id: Uuid,
    ) -> AnalyzerResult<
        impl Iterator<Item = <Self as EntityStore<Self::WorkerMarker>>::Handle<'store>>,
    > {
        Ok(self.query_plans(query_id)?.filter_map(|p| {
            p.worker_id()
                .and_then(|w| self.lookup::<Self::WorkerMarker>(w).ok())
        }))
    }

    /// Return the time at which a query started.
    fn query_epoch(&'store self, query_id: Uuid) -> AnalyzerResult<TimeUnixNanoSec> {
        Ok(self
            .lookup::<Self::QueryMarker>(query_id)?
            .earliest_timestamp())
    }

    // Plan-related functions.

    /// Return the tree of plans that processed a query.
    fn plan_tree(&'store self, query_id: Uuid) -> AnalyzerResult<plan_tree::PlanTree> {
        plan_tree::PlanTree::try_new(self.iter::<Self::PlanMarker>()?, query_id)
    }

    /// Return all operators that worked on any of the supplied plans.
    fn plans_operators(
        &'store self,
        plans: impl Iterator<Item = <Self as EntityStore<Self::PlanMarker>>::Handle<'store>>,
    ) -> AnalyzerResult<
        impl Iterator<Item = <Self as EntityStore<Self::OperatorMarker>>::Handle<'store>>,
    > {
        let plan_ids = plans.map(|plan| plan.id().uuid()).collect::<HashSet<_>>();
        Ok(self.iter::<Self::OperatorMarker>()?.filter(move |op| {
            op.plan_id()
                .is_some_and(|plan_id| plan_ids.contains(&plan_id))
        }))
    }

    // Operator-related functions.

    /// Return all ports of the supplied operators.
    fn operators_ports(
        &'store self,
        operators: impl Iterator<Item = <Self as EntityStore<Self::OperatorMarker>>::Handle<'store>>,
    ) -> AnalyzerResult<impl Iterator<Item = <Self as EntityStore<Self::PortMarker>>::Handle<'store>>>
    {
        let operator_ids = operators.map(|op| op.id().uuid()).collect::<HashSet<_>>();
        Ok(self.iter::<Self::PortMarker>()?.filter(move |port| {
            port.operator_id()
                .is_some_and(|op_id| operator_ids.contains(&op_id))
        }))
    }
}
