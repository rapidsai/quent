// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_analyzer::{EntityHandle, entity::Id, ref_tree::RefTreeNode};
use quent_query_engine_analyzer::{AnalyzerResult, QueryEngineModel, plan_tree::PlanTree};
use rustc_hash::FxHashSet as HashSet;
use uuid::Uuid;

use crate::{
    boilerplate::{Engine, Plan, Port, Query, Worker},
    model::{OperatorView, SimulatorModel},
    schema,
};

/// A view of the simulator model filtered to a specific query.
pub(crate) struct SimulatorModelQueryView<'a> {
    model: &'a SimulatorModel,
    pub(crate) engine: Engine<'a>,
    pub(crate) query: Query<'a>,
    pub(crate) plan_tree: PlanTree,
}

impl<'a> SimulatorModelQueryView<'a> {
    pub(crate) fn try_new(
        model: &'a SimulatorModel,
        query_id: Id<schema::Query>,
    ) -> AnalyzerResult<Self> {
        Ok(Self {
            model,
            engine: model.engine()?,
            query: model.lookup(query_id)?,
            plan_tree: model.plan_tree(query_id.uuid())?,
        })
    }

    pub(crate) fn workers(&self) -> impl Iterator<Item = Worker<'a>> {
        let mut seen = HashSet::default();
        self.plan_tree
            .iter()
            .filter_map(|plan| plan.worker)
            .filter(move |id| seen.insert(*id))
            .filter_map(|id| self.model.lookup::<schema::Worker>(id).ok())
    }

    pub(crate) fn plans(&self) -> impl Iterator<Item = Plan<'a>> {
        self.plan_tree.iter().map(|plan| {
            self.model
                .lookup::<schema::Plan>(plan.id)
                .expect("the plan tree was built from this immutable store")
        })
    }

    fn operator_nodes(&self) -> impl Iterator<Item = RefTreeNode<'a, schema::Operator>> {
        self.plan_tree.iter().flat_map(|plan| {
            self.model
                .ref_tree
                .ref_tree(Id::<schema::Plan>::new(plan.id))
                .expect("the plan tree was built from this reference tree")
                .children::<schema::Operator>()
        })
    }

    pub(crate) fn operators(&self) -> impl Iterator<Item = OperatorView<'a>> {
        self.operator_nodes().map(|operator| {
            self.model
                .lookup::<schema::Operator>(operator.entity_id())
                .expect("the reference tree was built from this immutable store")
        })
    }

    pub(crate) fn ports(&self) -> impl Iterator<Item = Port<'a>> {
        self.operator_nodes()
            .flat_map(|operator| operator.children::<schema::Port>())
            .map(|port| {
                self.model
                    .lookup::<schema::Port>(port.entity_id())
                    .expect("the reference tree was built from this immutable store")
            })
    }

    pub(crate) fn has_tasks(&self) -> bool {
        self.operator_nodes()
            .any(|operator| operator.children::<schema::Task>().next().is_some())
    }

    // TODO(johanpel): Account for work done by other queries when determining
    // the state of shared resources.
    pub(crate) fn visible_resource_tree_ids(&self) -> HashSet<Uuid> {
        let mut visible: HashSet<_> = self.workers().map(|worker| worker.id().uuid()).collect();
        visible.insert(self.engine.id().uuid());

        // Groups belong to the engine or a worker. Visit them before their resources.
        for entity in self.model.resource_groups().chain(self.model.resources()) {
            if self
                .model
                .parent_id(entity)
                .is_some_and(|id| visible.contains(&id))
            {
                visible.insert(entity.uuid());
            }
        }
        visible
    }
}
