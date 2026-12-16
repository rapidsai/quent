// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_analyzer::EntityHandle;
use quent_query_engine_analyzer::{AnalyzerResult, QueryEngineModel, plan_tree::PlanTree};
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use uuid::Uuid;

use crate::{
    boilerplate::{Engine, Plan, Port, Query, Worker},
    model::{OperatorView, SimulatorModel},
    schema,
};

/// A view of the simulator model filtered to a specific query
// TODO(johanpel): figure out a better way to construct these views, or to
// filter the data on a per query basis. This is generally tricky because the
// state of resources shared across workloads or the entire engine could be
// modified by other queries.
pub(crate) struct SimulatorModelQueryView<'a> {
    pub(crate) engine: Engine<'a>,
    pub(crate) query: Query<'a>,
    pub(crate) workers: HashMap<Uuid, Worker<'a>>,
    pub(crate) plans: HashMap<Uuid, Plan<'a>>,
    pub(crate) operators: HashMap<Uuid, OperatorView<'a>>,
    pub(crate) ports: HashMap<Uuid, Port<'a>>,
    pub(crate) plan_tree: PlanTree,
    pub(crate) has_tasks: bool,
    pub(crate) visible: HashSet<Uuid>,
}

impl<'a> SimulatorModelQueryView<'a> {
    pub(crate) fn try_new(model: &'a SimulatorModel, query_id: Uuid) -> AnalyzerResult<Self> {
        let engine = model.engine()?;
        let query = model.lookup::<schema::Query>(query_id)?;
        let plan_tree = model.plan_tree(query_id)?;
        let mut plans = HashMap::default();
        let mut workers = HashMap::default();
        for node in plan_tree.iter() {
            plans.insert(node.id, model.lookup::<schema::Plan>(node.id)?);
            if let Some(id) = node.worker
                && let Ok(worker) = model.lookup::<schema::Worker>(id)
            {
                workers.insert(id, worker);
            }
        }
        let operators: HashMap<Uuid, OperatorView<'a>> = model
            .plans_operators(plans.values().copied())?
            .map(|entity| (entity.id().uuid(), entity))
            .collect();
        let ports: HashMap<Uuid, Port<'a>> = model
            .operators_ports(operators.values().copied())?
            .map(|entity| (entity.id().uuid(), entity))
            .collect();
        let query_engine_group_ids: HashSet<Uuid> = std::iter::once(engine.id().uuid())
            .chain(std::iter::once(query.id().uuid()))
            .chain(workers.keys().copied())
            .chain(plans.keys().copied())
            .chain(operators.keys().copied())
            .chain(ports.keys().copied())
            .collect();

        let resource_group_ids: HashSet<_> = model
            .resource_groups()
            .map(|(id, _)| id)
            .filter(|&id| {
                model
                    .parent_id(id)
                    .is_some_and(|parent| query_engine_group_ids.contains(&parent))
            })
            .collect();
        let resources = model.resources().map(|(id, _)| id).filter(|&id| {
            model.parent_id(id).is_some_and(|parent| {
                query_engine_group_ids.contains(&parent) || resource_group_ids.contains(&parent)
            })
        });
        let tasks = model
            .tasks()?
            .filter(|task| {
                task.operator_id()
                    .is_some_and(|id| operators.contains_key(&id))
            })
            .map(|task| task.id().uuid());
        let mut tasks = tasks.peekable();
        let has_tasks = tasks.peek().is_some();
        let visible = query_engine_group_ids
            .iter()
            .copied()
            .chain(resource_group_ids.iter().copied())
            .chain(resources)
            .chain(tasks)
            .collect();

        Ok(Self {
            engine,
            query,
            workers,
            plans,
            operators,
            ports,
            plan_tree,
            has_tasks,
            visible,
        })
    }
}
