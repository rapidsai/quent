// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema;
use quent_analyzer::{EntityHandle, EntityStore, entity::Id};
use quent_query_engine_analyzer::QueryEngineModel;
use quent_query_engine_analyzer::{AnalyzerError, AnalyzerResult};
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use uuid::Uuid;

use crate::{
    boilerplate::{Engine, Plan, Port, Worker},
    model::{OperatorView, QueryView, SimulatorModel},
};

/// A view of the simulator model filtered to a specific query
// TODO(johanpel): figure out a better way to construct these views, or to
// filter the data on a per query basis. This is generally tricky because the
// state of resources shared across workloads or the entire engine could be
// modified by other queries.
pub(crate) struct SimulatorModelQueryView<'a> {
    engine: Engine<'a>,
    query: QueryView<'a>,
    workers: HashMap<Uuid, Worker<'a>>,
    plans: HashMap<Uuid, Plan<'a>>,
    operators: HashMap<Uuid, OperatorView<'a>>,
    ports: HashMap<Uuid, Port<'a>>,
    has_tasks: bool,
    pub(crate) visible: HashSet<Uuid>,
}

impl<'a> SimulatorModelQueryView<'a> {
    pub(crate) fn has_tasks(&self) -> bool {
        self.has_tasks
    }

    pub fn try_new(
        model: &'a SimulatorModel,
        query_id: Uuid,
    ) -> AnalyzerResult<SimulatorModelQueryView<'a>> {
        let engine = model.engine()?;
        let query = model.lookup::<schema::Query>(query_id)?;
        let workers: HashMap<Uuid, Worker<'a>> = model
            .query_workers(query_id)?
            .map(|entity| (entity.id().uuid(), entity))
            .collect();
        let plans: HashMap<Uuid, Plan<'a>> = model
            .query_plans(query_id)?
            .map(|entity| (entity.id().uuid(), entity))
            .collect();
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

        Ok(SimulatorModelQueryView {
            engine,
            query,
            workers,
            plans,
            operators,
            ports,
            has_tasks,
            visible,
        })
    }
}

macro_rules! entity_store {
    ($marker:ident, $entity:ty, $field:ident) => {
        impl<'view> EntityStore<schema::$marker> for SimulatorModelQueryView<'view> {
            type Error = AnalyzerError;
            type Handle<'a>
                = $entity
            where
                Self: 'a;

            fn entity_ids(&self) -> AnalyzerResult<impl Iterator<Item = Id<schema::$marker>>> {
                Ok(self.$field.keys().copied().map(Id::new))
            }

            fn entities(&self) -> AnalyzerResult<impl Iterator<Item = Self::Handle<'_>>> {
                Ok(self.$field.values().copied())
            }

            fn entity(
                &self,
                id: impl Into<Id<schema::$marker>>,
            ) -> AnalyzerResult<Option<Self::Handle<'_>>> {
                Ok(self.$field.get(&id.into().uuid()).copied())
            }
        }
    };
    (single $marker:ident, $entity:ty, $field:ident) => {
        impl<'view> EntityStore<schema::$marker> for SimulatorModelQueryView<'view> {
            type Error = AnalyzerError;
            type Handle<'a>
                = $entity
            where
                Self: 'a;

            fn entity_ids(&self) -> AnalyzerResult<impl Iterator<Item = Id<schema::$marker>>> {
                Ok(std::iter::once(Id::new(self.$field.id().uuid())))
            }

            fn entities(&self) -> AnalyzerResult<impl Iterator<Item = Self::Handle<'_>>> {
                Ok(std::iter::once(self.$field))
            }

            fn entity(
                &self,
                id: impl Into<Id<schema::$marker>>,
            ) -> AnalyzerResult<Option<Self::Handle<'_>>> {
                Ok((self.$field.id().uuid() == id.into().uuid()).then_some(self.$field))
            }
        }
    };
}

entity_store!(single Engine, Engine<'a>, engine);
entity_store!(single Query, QueryView<'a>, query);
entity_store!(Worker, Worker<'a>, workers);
entity_store!(Plan, Plan<'a>, plans);
entity_store!(Operator, OperatorView<'a>, operators);
entity_store!(Port, Port<'a>, ports);

impl<'view, 'store> QueryEngineModel<'store> for SimulatorModelQueryView<'view>
where
    'view: 'store,
{
    type EngineMarker = schema::Engine;
    type QueryMarker = schema::Query;
    type WorkerMarker = schema::Worker;
    type PlanMarker = schema::Plan;
    type OperatorMarker = schema::Operator;
    type PortMarker = schema::Port;

    fn engine(&'store self) -> AnalyzerResult<Engine<'store>> {
        Ok(self.engine)
    }
}
