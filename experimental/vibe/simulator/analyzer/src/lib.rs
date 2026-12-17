// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_analyzer::{EntityHandle, entity::Id};
use quent_events::Event;
use quent_query_engine_analyzer::{AnalyzerResult, entities, ui::UiAnalyzer};
use quent_query_engine_ui::{DataFlowTimelineBinned, OperatorFilter, QueryBundle, QueryFilter};
use quent_time::SpanNanoSec;
use quent_ui::timeline::{
    categorical::CategoricalTimelineRequest,
    request::{BulkChunkedTimelineRequest, BulkTimelineRequest, SingleTimelineRequest},
    response::{BulkChunkedTimelinesResponse, BulkTimelinesResponse, SingleTimelineResponse},
};
use rustc_hash::FxHashSet as HashSet;
use uuid::Uuid;

use crate::boilerplate::{engine_custom_attributes, engine_to_ui, query_to_ui};
use crate::model::SimulatorModel;
use crate::schema::{SimulatorEvent, SimulatorStore};

mod boilerplate;
mod data_flow;
mod error;
mod quantity;
mod query_bundle;
mod resource_timeline;
#[cfg(not(target_arch = "wasm32"))]
mod viewer;

pub mod model;
pub mod schema;
pub mod view;

pub use crate::boilerplate::Task;
#[cfg(not(target_arch = "wasm32"))]
pub use crate::viewer::Viewer;
pub use quent_query_engine_analyzer::QueryEngineModel;

pub struct SimulatorUiAnalyzer {
    pub model: SimulatorModel,
}

fn entity_span(entity: &impl EntityHandle) -> Result<SpanNanoSec, quent_time::TimeError> {
    SpanNanoSec::try_new(entity.earliest_timestamp(), entity.latest_timestamp())
}

impl UiAnalyzer for SimulatorUiAnalyzer {
    type Event = SimulatorEvent;
    type Model = SimulatorModel;

    fn extract_engine(
        engine_id: Uuid,
        events: impl Iterator<Item = Event<SimulatorEvent>>,
    ) -> AnalyzerResult<quent_query_engine_ui::Engine> {
        for event in events {
            if let SimulatorEvent::Engine(schema::EngineEvent::Init {
                implementation,
                instance_name,
                configuration,
            }) = event.data
            {
                return Ok(quent_query_engine_ui::Engine {
                    id: engine_id,
                    start_time_unix_ns: Some(event.timestamp),
                    duration_s: None,
                    instance_name,
                    custom_attributes: engine_custom_attributes(&configuration),
                    implementation: Some(quent_query_engine_ui::EngineImplementationAttributes {
                        name: implementation.name,
                        version: implementation.version,
                        custom_attributes: implementation.custom_attributes.0,
                    }),
                });
            }
        }
        Ok(quent_query_engine_ui::Engine::new(engine_id))
    }

    fn engine_initial_group_by_attribute() -> Option<String> {
        Some("workers".to_owned())
    }

    fn query_initial_group_by_attribute(&self) -> Option<String> {
        Some("workload".to_owned())
    }

    fn try_new(
        engine_id: Uuid,
        events: impl Iterator<Item = Event<SimulatorEvent>>,
    ) -> AnalyzerResult<Self> {
        let store = SimulatorStore::try_from_events(events)?;
        let model = SimulatorModel::try_new(engine_id.into(), store)?;

        tracing::info!(
            engines = 1,
            workers = model.store.entity_ids::<schema::Worker>()?.count(),
            plans = model.store.entity_ids::<schema::Plan>()?.count(),
            operators = model.store.entity_ids::<schema::Operator>()?.count(),
            ports = model.store.entity_ids::<schema::Port>()?.count(),
            task_executors = model.store.entity_ids::<schema::TaskExecutor>()?.count(),
            networks = model.store.entity_ids::<schema::Network>()?.count(),
            gpus = model.store.entity_ids::<schema::Gpu>()?.count(),
            host_memories = model.store.entity_ids::<schema::HostMemory>()?.count(),
            storages = model.store.entity_ids::<schema::Storage>()?.count(),
            gpu_memories = model.store.entity_ids::<schema::GpuMemory>()?.count(),
            task_executor_threads = model
                .store
                .entity_ids::<schema::TaskExecutorThread>()?
                .count(),
            storage_channels = model.store.entity_ids::<schema::StorageChannel>()?.count(),
            pcie_channels = model.store.entity_ids::<schema::PcieChannel>()?.count(),
            network_channels = model.store.entity_ids::<schema::NetworkChannel>()?.count(),
            queries = model.store.entity_ids::<schema::Query>()?.count(),
            tasks = model.store.entity_ids::<schema::Task>()?.count(),
        );

        Ok(Self { model })
    }

    fn engine(&self) -> AnalyzerResult<quent_query_engine_ui::Engine> {
        engine_to_ui(self.model.engine_events()?)
    }

    fn queries(&self) -> AnalyzerResult<Vec<quent_query_engine_ui::Query>> {
        self.model
            .store
            .entities::<schema::Query>()?
            .map(query_to_ui)
            .collect()
    }

    fn query_bundle(&self, query_id: Uuid) -> AnalyzerResult<QueryBundle> {
        query_bundle::build(&self.model, query_id)
    }

    fn query_engine_model(&self) -> &Self::Model {
        &self.model
    }

    fn list_entities(
        &self,
        request: quent_ui::entities::request::EntityListRequest<QueryFilter, OperatorFilter>,
    ) -> AnalyzerResult<quent_query_engine_ui::EntityListResponse> {
        let query_id = request.app_params.query_id.into();
        let epoch = self.model.query_epoch(query_id)?;
        let entry = request.entry;
        let window = entry.window.try_into_span(epoch)?;
        let scope = entry
            .filter
            .scope
            .as_ref()
            .map(|scope| self.model.resolve_scope(scope))
            .transpose()?;
        let operator_ids = operator_ids(entry.application);

        let view = self.model.query_view(query_id)?;
        entities::list_entities(
            view.tasks()
                .filter(|task| operator_matches(&operator_ids, task.operator_id())),
            |task| {
                task.usages()
                    .map(|(_, span, claim)| (claim.resource_id, span))
            },
            |task| task.operator_id().map(|id| id.uuid()),
            Task::try_to_ui_fsm,
            entities::ListQuery {
                scope: scope.as_ref(),
                window,
                filter: &entry.filter,
                sort: entry.sort,
                page: entry.page,
                epoch,
            },
        )
    }

    fn single_resource_timeline(
        &self,
        request: SingleTimelineRequest<QueryFilter, OperatorFilter>,
    ) -> AnalyzerResult<SingleTimelineResponse> {
        resource_timeline::single(&self.model, request)
    }

    fn bulk_resource_timeline(
        &self,
        request: BulkTimelineRequest<QueryFilter, OperatorFilter>,
    ) -> AnalyzerResult<BulkTimelinesResponse> {
        resource_timeline::bulk(&self.model, request)
    }

    fn bulk_chunked_resource_timeline(
        &self,
        request: BulkChunkedTimelineRequest<QueryFilter, OperatorFilter>,
    ) -> AnalyzerResult<BulkChunkedTimelinesResponse> {
        resource_timeline::bulk_chunked(&self.model, request)
    }

    fn data_flow_timeline(
        &self,
        request: CategoricalTimelineRequest<QueryFilter>,
    ) -> AnalyzerResult<DataFlowTimelineBinned> {
        data_flow::build(&self.model, request)
    }
}

fn operator_ids(filter: OperatorFilter) -> HashSet<Id<schema::Operator>> {
    filter.operator_ids.into_iter().map(Id::from).collect()
}

/// True when `operator_ids` is empty (no filter) or contains `task_operator_id`.
fn operator_matches(
    operator_ids: &HashSet<Id<schema::Operator>>,
    task_operator_id: Option<Id<schema::Operator>>,
) -> bool {
    operator_ids.is_empty() || task_operator_id.is_some_and(|id| operator_ids.contains(&id))
}
