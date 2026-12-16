// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_analyzer::{EntityHandle, entity::Id};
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
    pub(crate) fn try_new(
        model: &'a SimulatorModel,
        query_id: Id<schema::Query>,
    ) -> AnalyzerResult<Self> {
        let engine = model.engine()?;
        let query = model.lookup(query_id)?;
        let plan_tree = model.plan_tree(query_id.uuid())?;
        let mut plans = HashMap::default();
        let mut workers = HashMap::default();
        let mut operators = HashMap::default();
        let mut ports = HashMap::default();
        let mut task_ids = HashSet::default();
        for node in plan_tree.iter() {
            let plan = model.lookup::<schema::Plan>(node.id)?;
            plans.insert(node.id, plan);
            if let Some(id) = node.worker
                && let Ok(worker) = model.lookup::<schema::Worker>(id)
            {
                workers.insert(id, worker);
            }

            let plan_node = model
                .ref_tree
                .ref_tree(plan.id())
                .map_err(quent_analyzer::Error::from)?;
            for operator in plan_node.children::<schema::Operator>() {
                let id = operator.entity_id();
                operators.insert(id.uuid(), model.lookup::<schema::Operator>(id)?);
                for port in operator.children::<schema::Port>() {
                    let id = port.entity_id();
                    ports.insert(id.uuid(), model.lookup::<schema::Port>(id)?);
                }
                for task in operator.children::<schema::Task>() {
                    task_ids.insert(task.entity_id().uuid());
                }
            }
        }

        let query_engine_group_ids: HashSet<Uuid> = std::iter::once(engine.id().uuid())
            .chain(std::iter::once(query.id().uuid()))
            .chain(workers.keys().copied())
            .chain(plans.keys().copied())
            .chain(operators.keys().copied())
            .chain(ports.keys().copied())
            .collect();

        let resource_group_ids: HashSet<_> = model
            .resource_groups()
            .filter(|&group| {
                model
                    .parent_id(group)
                    .is_some_and(|parent| query_engine_group_ids.contains(&parent))
            })
            .map(schema::SimulatorEntityId::uuid)
            .collect();
        let resources = model.resources().filter(|&resource| {
            model.parent_id(resource).is_some_and(|parent| {
                query_engine_group_ids.contains(&parent) || resource_group_ids.contains(&parent)
            })
        });

        let has_tasks = !task_ids.is_empty();
        let mut visible = task_ids;
        visible.extend(resources.map(schema::SimulatorEntityId::uuid));
        visible.extend(resource_group_ids);
        visible.extend(query_engine_group_ids);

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
