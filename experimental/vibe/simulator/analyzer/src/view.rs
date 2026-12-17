// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_analyzer::{EntityHandle, entity::Id, ref_tree::RefTreeNode};
use quent_query_engine_analyzer::{AnalyzerResult, QueryEngineModel, plan_tree::PlanTree};
use rustc_hash::FxHashSet as HashSet;
use uuid::Uuid;

use crate::{
    boilerplate::{Plan, Port, Task, Worker},
    model::{OperatorView, SimulatorModel},
    schema,
};

/// A view of the simulator model filtered to a specific query.
pub(crate) struct SimulatorModelQueryView<'a> {
    model: &'a SimulatorModel,
    pub(crate) plan_tree: PlanTree<schema::Plan, schema::Worker>,
}

impl<'a> SimulatorModelQueryView<'a> {
    pub(crate) fn try_new(
        model: &'a SimulatorModel,
        query_id: Id<schema::Query>,
    ) -> AnalyzerResult<Self> {
        Ok(Self {
            model,
            plan_tree: model.plan_tree(query_id)?,
        })
    }

    pub(crate) fn workers(&self) -> impl Iterator<Item = Worker<'a>> {
        let mut seen = HashSet::default();
        self.plan_tree
            .iter()
            .filter_map(|plan| plan.worker)
            .filter(move |id| seen.insert(*id))
            .filter_map(|id| self.model.worker(id).ok())
    }

    pub(crate) fn plans(&self) -> impl Iterator<Item = Plan<'a>> {
        self.plan_tree.iter().map(|plan| {
            self.model
                .plan(plan.id)
                .expect("the plan tree was built from this immutable store")
        })
    }

    fn operator_nodes(&self) -> impl Iterator<Item = RefTreeNode<'a, schema::Operator>> {
        self.plan_tree.iter().flat_map(|plan| {
            self.model
                .ref_tree
                .ref_tree(plan.id)
                .expect("the plan tree was built from this reference tree")
                .children::<schema::Operator>()
        })
    }

    pub(crate) fn operators(&self) -> impl Iterator<Item = OperatorView<'a>> {
        self.operator_nodes().map(|operator| {
            self.model
                .operator(operator.entity_id())
                .expect("the reference tree was built from this immutable store")
        })
    }

    pub(crate) fn ports(&self) -> impl Iterator<Item = Port<'a>> {
        self.operator_nodes()
            .flat_map(|operator| operator.children::<schema::Port>())
            .map(|port| {
                self.model
                    .port(port.entity_id())
                    .expect("the reference tree was built from this immutable store")
            })
    }

    pub(crate) fn tasks(&self) -> impl Iterator<Item = Task<'a>> {
        self.operator_nodes()
            .flat_map(|operator| operator.children::<schema::Task>())
            .map(|task| {
                self.model
                    .task(task.entity_id())
                    .expect("native store lookups are infallible")
                    .expect("the reference tree was built from this immutable store")
            })
    }

    // TODO(johanpel): Account for work done by other queries when determining
    // the state of shared resources.
    pub(crate) fn visible_resource_tree_ids(&self) -> HashSet<Uuid> {
        let mut visible: HashSet<_> = self.workers().map(|worker| worker.id().uuid()).collect();
        visible.extend(self.model.ref_tree.roots());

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
