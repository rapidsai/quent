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

use std::hash::Hash;

use quent_analyzer::{EntityHandle, entity::Id};
use quent_events::EntityMarker;
use quent_time::{TimeUnixNanoSec, span::SpanUnixNanoSec};

mod error;
pub use error::AnalyzerError;

pub type AnalyzerResult<T> = Result<T, AnalyzerError>;

pub mod plan_tree;

// UI related mods
pub mod entities;
pub mod ui;

/// Read-only analyzer API for a plan entity.
pub trait PlanEntity: EntityHandle {
    type Query: EntityMarker;
    type Worker: EntityMarker;
    type Port: EntityMarker;

    /// Returns the query ID for a root plan, or `None` for a derived plan.
    fn parent_query_id(&self) -> Option<Id<Self::Query>>;

    /// Returns the ID of the plan this plan was derived from, if any.
    fn parent_plan_id(&self) -> Option<Id<Self::Entity>>;

    /// Returns the worker ID if a worker executes this plan directly.
    fn worker_id(&self) -> Option<Id<Self::Worker>>;

    /// Returns each data flow edge as a pair of source and target port IDs.
    fn edges(&self) -> impl Iterator<Item = (Id<Self::Port>, Id<Self::Port>)> + '_;
}

/// Read-only analyzer API for an operator entity.
pub trait OperatorEntity: EntityHandle {
    type Plan: EntityMarker;

    /// Returns the ID of the plan containing this operator, if known.
    fn plan_id(&self) -> Option<Id<Self::Plan>>;

    /// Returns the IDs of the operators in the parent plan from which this
    /// operator was derived.
    fn parent_operator_ids(&self) -> impl ExactSizeIterator<Item = Id<Self::Entity>> + '_;

    /// Returns the time span covering the operator's activity, if known.
    /// This span includes any idle time between periods of activity.
    fn active_span(&self) -> Option<SpanUnixNanoSec>;

    /// Returns the kind of operation, such as a scan or join, if known.
    fn operator_type_name(&self) -> Option<&str>;
}

/// Read-only analyzer API for a port entity.
pub trait PortEntity: EntityHandle {
    type Operator: EntityMarker;

    /// Returns the ID of the operator that owns this input or output, if known.
    fn operator_id(&self) -> Option<Id<Self::Operator>>;
}

/// Provides borrowed handles for the entities in a query engine.
///
/// Looking up a single entity by ID returns [`AnalyzerError::InvalidId`] if
/// the model has no entity of the requested type with that ID.
pub trait QueryEngineModel {
    type Query: EntityMarker + Copy + PartialEq;
    type Worker: EntityMarker;
    type Plan: EntityMarker + Eq + Hash;
    type Operator: EntityMarker;
    type Port: EntityMarker;

    /// Returns the engine that ran the queries in this model.
    fn engine(&self) -> AnalyzerResult<impl EntityHandle>;

    /// Returns all recorded queries in unspecified order.
    fn queries(
        &self,
    ) -> AnalyzerResult<impl Iterator<Item = impl EntityHandle<Entity = Self::Query>>>;

    /// Returns a query by ID. Use [`Self::query_plans`] to find its plans.
    fn query(&self, id: Id<Self::Query>)
    -> AnalyzerResult<impl EntityHandle<Entity = Self::Query>>;

    /// Looks up a worker by ID, such as one from [`PlanEntity::worker_id`].
    fn worker(
        &self,
        id: Id<Self::Worker>,
    ) -> AnalyzerResult<impl EntityHandle<Entity = Self::Worker>>;

    /// Looks up a plan by ID, such as one from [`OperatorEntity::plan_id`].
    fn plan(
        &self,
        id: Id<Self::Plan>,
    ) -> AnalyzerResult<
        impl PlanEntity<
            Entity = Self::Plan,
            Query = Self::Query,
            Worker = Self::Worker,
            Port = Self::Port,
        >,
    >;

    /// Looks up an operator by ID, such as one from [`PortEntity::operator_id`].
    fn operator(
        &self,
        id: Id<Self::Operator>,
    ) -> AnalyzerResult<impl OperatorEntity<Entity = Self::Operator, Plan = Self::Plan>>;

    /// Looks up a port by ID, including either endpoint of an edge returned
    /// by [`PlanEntity::edges`].
    fn port(
        &self,
        id: Id<Self::Port>,
    ) -> AnalyzerResult<impl PortEntity<Entity = Self::Port, Operator = Self::Operator>>;

    /// Returns all plans belonging to a query in unspecified order.
    ///
    /// Use [`Self::plan_tree`] to validate and traverse the hierarchy.
    fn query_plans(
        &self,
        query_id: Id<Self::Query>,
    ) -> AnalyzerResult<
        impl Iterator<
            Item = impl PlanEntity<
                Entity = Self::Plan,
                Query = Self::Query,
                Worker = Self::Worker,
                Port = Self::Port,
            >,
        >,
    >;

    /// Returns the timestamp of the query's earliest recorded event.
    fn query_epoch(&self, query_id: Id<Self::Query>) -> AnalyzerResult<TimeUnixNanoSec> {
        Ok(self.query(query_id)?.earliest_timestamp())
    }

    /// Returns the hierarchy of plans derived from the query's root plan.
    ///
    /// # Errors
    ///
    /// Returns [`AnalyzerError::Validation`] if the query has no root plan,
    /// has multiple roots, or has a leaf plan without a worker.
    fn plan_tree(
        &self,
        query_id: Id<Self::Query>,
    ) -> AnalyzerResult<plan_tree::PlanTree<Self::Plan, Self::Worker>> {
        plan_tree::PlanTree::try_new(self.query_plans(query_id)?, query_id)
    }
}
