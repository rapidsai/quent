// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! A common domain model for analyzing query engines.
//!
//! Query engines can describe their application-specific entities and
//! events in their own Quent schemas. Many of the concepts represented
//! by these schemas, such as queries, plans and operators, are common
//! across query engines.
//!
//! [`QueryEngineModel`] defines these common concepts and their
//! relationships. This allows analyses to be reused across query
//! engines and provides a common basis for comparing their behavior.
//!
//! [`ui::UiAnalyzer`] defines the additional functionality required
//! to visualize query engine recordings in the Quent UI.
//!
//! The two traits are separate because analyses of query engine
//! recordings may also be useful outside the UI. For example, a
//! command-line tool or an automated benchmark may use
//! [`QueryEngineModel`] directly without having to implement the
//! data conversions required by [`ui::UiAnalyzer`].

use std::{fmt::Debug, hash::Hash};

use quent_time::{TimeUnixNanoSec, span::SpanUnixNanoSec};

mod error;
pub use error::AnalyzerError;

pub type AnalyzerResult<T> = Result<T, AnalyzerError>;

pub mod plan_tree;

// UI related mods
pub mod entities;
pub mod ui;

/// A query's root plan or a plan derived from another plan.
#[derive(Debug)]
pub struct Plan<PlanId, QueryId, WorkerId> {
    pub id: PlanId,
    pub parent: PlanParent<QueryId, PlanId>,
    /// The worker that executes this plan directly, if any.
    pub worker_id: Option<WorkerId>,
}

/// A root plan belongs to a query. A derived plan belongs to its parent plan.
#[derive(Debug)]
pub enum PlanParent<QueryId, PlanId> {
    Query(QueryId),
    Plan(PlanId),
}

/// An operation within a query plan, such as a scan, filter or join.
#[derive(Debug)]
pub struct Operator<'a, OperatorId, PlanId> {
    pub id: OperatorId,
    pub plan_id: Option<PlanId>,
    /// Operators in the parent plan from which this operator was derived.
    pub parent_operator_ids: Vec<OperatorId>,
    pub operator_type_name: Option<&'a str>,
}

/// An input or output of an operator.
#[derive(Debug)]
pub struct Port<PortId, OperatorId> {
    pub id: PortId,
    pub operator_id: Option<OperatorId>,
}

/// A directed connection between two ports in a plan.
#[derive(Debug)]
pub struct Edge<PortId> {
    pub source: PortId,
    pub target: PortId,
}

/// Describes the relationships between queries, plans, operators, ports and workers.
///
/// Each engine maps its recorded events to these relationships so that the
/// same analysis can run on different engines. For example, [`Self::plan_tree`]
/// builds a hierarchy of plans from [`Self::query_plans`].
///
/// Other analyses could use these relationships to answer questions like these.
///
/// - Which logical operators gave rise to a physical operator?
/// - How does data flow between operators through their ports?
/// - Which workers executed each part of a query?
/// - How did different engines plan and execute the same query?
///
/// Each engine chooses how to identify its entities.
/// A single plan type can use `Id<Plan>`. An engine with separate logical
/// and physical plan types can use an enum holding `Id<LogicalPlan>` or
/// `Id<PhysicalPlan>` so each lookup identifies the right store.
///
/// Looking up a single entity by ID returns [`AnalyzerError::InvalidId`] if
/// the model has no entity of the requested type with that ID.
pub trait QueryEngineModel {
    type EngineId;
    type QueryId: Copy + PartialEq + Debug;
    // TODO(johanpel): Remove workers from the query engine domain model.
    type WorkerId;
    type PlanId: Eq + Hash + Debug;
    type OperatorId;
    type PortId;

    /// Identifies the engine that ran the queries in this model.
    fn engine(&self) -> Self::EngineId;

    /// Returns the span from the engine's first recorded event to its last.
    fn engine_span(&self) -> AnalyzerResult<SpanUnixNanoSec>;

    /// Returns the IDs of all recorded queries in unspecified order.
    fn queries(&self) -> AnalyzerResult<impl Iterator<Item = Self::QueryId>>;

    /// Returns the timestamp of the query's earliest recorded event.
    fn query_epoch(&self, query_id: Self::QueryId) -> AnalyzerResult<TimeUnixNanoSec>;

    /// Returns all plans belonging to a query in unspecified order.
    ///
    /// Use [`Self::plan_tree`] to validate and traverse the hierarchy.
    fn query_plans(
        &self,
        query_id: Self::QueryId,
    ) -> AnalyzerResult<impl Iterator<Item = Plan<Self::PlanId, Self::QueryId, Self::WorkerId>>>;

    /// Returns the hierarchy of plans derived from the query's root plan.
    ///
    /// # Errors
    ///
    /// Returns [`AnalyzerError::Validation`] if the query has no root plan,
    /// has multiple roots, or has a leaf plan without a worker.
    fn plan_tree(
        &self,
        query_id: Self::QueryId,
    ) -> AnalyzerResult<plan_tree::PlanTree<Self::PlanId, Self::WorkerId>> {
        plan_tree::PlanTree::try_new(self.query_plans(query_id)?, query_id)
    }

    /// Looks up a plan by ID, such as one from [`Operator::plan_id`].
    fn plan(
        &self,
        id: Self::PlanId,
    ) -> AnalyzerResult<Plan<Self::PlanId, Self::QueryId, Self::WorkerId>>;

    /// Returns all operators in the plan in unspecified order, including
    /// operators with no data flow edges.
    fn plan_operators(
        &self,
        plan_id: Self::PlanId,
    ) -> AnalyzerResult<impl Iterator<Item = Operator<'_, Self::OperatorId, Self::PlanId>>>;

    /// Returns the data flow edges in the plan.
    fn plan_edges(
        &self,
        id: Self::PlanId,
    ) -> AnalyzerResult<impl Iterator<Item = Edge<Self::PortId>>>;

    /// Looks up an operator by ID, such as one from [`Port::operator_id`].
    fn operator(
        &self,
        id: Self::OperatorId,
    ) -> AnalyzerResult<Operator<'_, Self::OperatorId, Self::PlanId>>;

    /// Returns all ports of the operator in unspecified order, including
    /// ports with no data flow edges.
    fn operator_ports(
        &self,
        operator_id: Self::OperatorId,
    ) -> AnalyzerResult<impl Iterator<Item = Port<Self::PortId, Self::OperatorId>>>;

    /// Returns the time span covering the operator's activity, if known.
    /// This span includes any idle time between periods of activity.
    fn operator_active_span(&self, id: Self::OperatorId) -> Option<SpanUnixNanoSec>;

    /// Looks up a port by ID, including either endpoint of an edge returned
    /// by [`Self::plan_edges`].
    fn port(&self, id: Self::PortId) -> AnalyzerResult<Port<Self::PortId, Self::OperatorId>>;
}
