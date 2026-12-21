// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Provides simulator analysis and entity conversions for the Quent UI.

use quent_analyzer::{EntityHandle, fsm::TransitionHandle};
use quent_dynamic_attributes::DynamicAttribute;
use quent_events::{Event, EventModel};
use quent_query_engine_analyzer::{
    AnalyzerError, PlanParent, QueryEngineModel, Result, entities,
    ui::{UiAnalyzer, UiTimelineAnalyzer},
};
use quent_query_engine_ui::{
    self as query_engine_ui, DataFlowTimelineBinned, OperatorFilter, QueryBundle, QueryFilter,
};
use quent_time::{
    TimeUnixNanoSec, Timestamp, span::SpanUnixNanoSec, to_secs, to_secs_relative,
    try_to_secs_relative,
};
use quent_ui::{
    fsm::{FiniteStateMachine, FsmResourceUsage, FsmTransition},
    timeline::{
        categorical::CategoricalTimelineRequest,
        request::{BulkChunkedTimelineRequest, BulkTimelineRequest, SingleTimelineRequest},
        response::{BulkChunkedTimelinesResponse, BulkTimelinesResponse, SingleTimelineResponse},
    },
};
use uuid::Uuid;

use crate::{
    Task, data_flow, domain,
    model::SimulatorModel,
    operator_ids, operator_matches, quantity, query_bundle, resource_timeline,
    schema::{
        self, SimulatorEvent, SimulatorStore, engine::EngineEvents, operator::OperatorEvents,
        plan::PlanEvents, port::PortEvents, query::QueryEvents, task::TaskTransitionHandle,
        worker::WorkerEvents,
    },
    task::claims,
};

pub struct SimulatorUiAnalyzer {
    pub model: SimulatorModel,
}

impl SimulatorUiAnalyzer {
    /// Returns reconstructed NVTX models keyed by capture entity ID.
    pub fn nvtx_models(&self) -> impl Iterator<Item = (Uuid, &quent_nvtx_analyzer::NvtxModel)> {
        self.model.nvtx.iter().map(|(&id, model)| (id, model))
    }
}

impl UiAnalyzer for SimulatorUiAnalyzer {
    type Event = SimulatorEvent;
    type Model = SimulatorModel;

    fn extract_engine(
        engine_id: Uuid,
        events: impl Iterator<Item = Event<SimulatorEvent>>,
    ) -> Result<query_engine_ui::Engine> {
        for event in events {
            if let SimulatorEvent::Engine(schema::EngineEvent::Init {
                implementation,
                instance_name,
                configuration,
            }) = event.data
            {
                return Ok(query_engine_ui::Engine {
                    id: engine_id,
                    start_time_unix_ns: Some(event.timestamp),
                    duration_s: None,
                    instance_name,
                    custom_attributes: engine_custom_attributes(&configuration),
                    implementation: Some(query_engine_ui::EngineImplementationAttributes {
                        name: implementation.name,
                        version: implementation.version,
                        custom_attributes: implementation.custom_attributes.0,
                    }),
                });
            }
        }
        Ok(query_engine_ui::Engine::new(engine_id))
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
    ) -> Result<Self> {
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

    fn engine(&self) -> Result<query_engine_ui::Engine> {
        Ok(engine_to_ui(self.model.engine_events()?))
    }

    fn queries(&self) -> Result<Vec<query_engine_ui::Query>> {
        self.model
            .store
            .entities::<schema::Query>()?
            .map(query_to_ui)
            .collect()
    }

    fn query_bundle(&self, query_id: Uuid) -> Result<QueryBundle> {
        query_bundle::build(&self.model, query_id)
    }

    fn query_engine_model(&self) -> &Self::Model {
        &self.model
    }

    fn list_entities(
        &self,
        request: quent_ui::entities::request::EntityListRequest<QueryFilter, OperatorFilter>,
    ) -> Result<query_engine_ui::EntityListResponse> {
        let entry = request.entry;
        if let Some(name) = entry.filter.entity_type_name.as_deref()
            && !schema::Simulator::schema()
                .entities()
                .any(|entity| entity.path() == name)
        {
            return Err(AnalyzerError::UnknownEntityType(name.to_owned()));
        }

        let query_id = request.app_params.query_id.into();
        let epoch = self.model.query_epoch(query_id)?;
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

    fn data_flow_timeline(
        &self,
        request: CategoricalTimelineRequest<QueryFilter>,
    ) -> Result<DataFlowTimelineBinned> {
        data_flow::build(&self.model, request)
    }
}

impl UiTimelineAnalyzer for SimulatorUiAnalyzer {
    fn single_resource_timeline(
        &self,
        request: SingleTimelineRequest<QueryFilter, OperatorFilter>,
    ) -> Result<SingleTimelineResponse> {
        resource_timeline::single(&self.model, request)
    }

    fn bulk_resource_timeline(
        &self,
        request: BulkTimelineRequest<QueryFilter, OperatorFilter>,
    ) -> Result<BulkTimelinesResponse> {
        resource_timeline::bulk(&self.model, request)
    }

    fn bulk_chunked_resource_timeline(
        &self,
        request: BulkChunkedTimelineRequest<QueryFilter, OperatorFilter>,
    ) -> Result<BulkChunkedTimelinesResponse> {
        resource_timeline::bulk_chunked(&self.model, request)
    }
}

// TODO(johanpel): Generate these conversions from schema metadata. See
// https://github.com/rapidsai/quent/issues/288.

fn engine_custom_attributes(configuration: &schema::EngineConfiguration) -> Vec<DynamicAttribute> {
    vec![
        DynamicAttribute::u64("workers", configuration.workers),
        DynamicAttribute::u64("threads_per_worker", configuration.threads_per_worker),
        DynamicAttribute::u64("gpus_per_worker", configuration.gpus_per_worker),
        DynamicAttribute::u64("num_workloads", configuration.num_workloads),
        DynamicAttribute::u64("num_queries", configuration.num_queries),
    ]
}

/// Returns the engine details for the UI, including a duration only if an
/// exit event was recorded.
pub(crate) fn engine_to_ui(engine: impl EngineEvents) -> query_engine_ui::Engine {
    let init = engine.init();
    let span = engine.time_span();
    query_engine_ui::Engine {
        id: engine.id().uuid(),
        start_time_unix_ns: Some(span.start()),
        duration_s: engine.exit().map(|_| to_secs(span.duration())),
        instance_name: init.and_then(|event| event.instance_name().clone()),
        custom_attributes: init
            .map(|event| engine_custom_attributes(event.configuration()))
            .unwrap_or_default(),
        implementation: init.map(|event| {
            let implementation = event.implementation();
            query_engine_ui::EngineImplementationAttributes {
                name: implementation.name.clone(),
                version: implementation.version.clone(),
                custom_attributes: implementation.custom_attributes.0.clone(),
            }
        }),
    }
}

/// Returns the worker details for the UI, leaving the end time unset if
/// no exit event was recorded.
pub(crate) fn worker_to_ui(worker: impl WorkerEvents) -> query_engine_ui::Worker {
    let init = worker.init();
    query_engine_ui::Worker {
        id: worker.id().uuid(),
        parent_engine_id: init.as_ref().map(|event| event.parent_engine_id().target),
        instance_name: init.map(|event| event.instance_name().clone()),
        start_unix_ns: Some(worker.earliest_timestamp()),
        end_unix_ns: worker.exit().is_some().then(|| worker.latest_timestamp()),
    }
}

/// Returns the query summary with phase times relative to the query start.
pub(crate) fn query_to_ui(query: impl QueryEvents) -> Result<query_engine_ui::Query> {
    let init = query.init();
    let epoch = query.earliest_timestamp();
    let relative = |timestamp| try_to_secs_relative(timestamp, epoch);
    Ok(query_engine_ui::Query {
        id: query.id().uuid(),
        instance_name: init.map(|event| event.instance_name().clone()),
        custom_attributes: init
            .map(|event| {
                vec![
                    DynamicAttribute::string("workload", event.workload().clone()),
                    DynamicAttribute::u64("query_index", *event.query_index()),
                ]
            })
            .unwrap_or_default(),
        start_unix_ns: Some(epoch),
        planning_s: query
            .planning()
            .map(|event| relative(event.timestamp()))
            .transpose()?,
        executing_s: query
            .executing()
            .map(|event| relative(event.timestamp()))
            .transpose()?,
        completed_s: query
            .done()
            .map(|event| relative(event.timestamp()))
            .transpose()?,
    })
}

/// Returns the plan for the UI with its parent plan ID, or its query ID
/// for a root plan.
pub(crate) fn plan_to_ui(events: &impl PlanEvents) -> query_engine_ui::Plan {
    let plan = domain::plan(events);
    query_engine_ui::Plan {
        id: plan.id.uuid(),
        instance_name: Some(events.declaration().instance_name().clone()),
        parent: Some(match plan.parent {
            PlanParent::Query(id) => id.uuid(),
            PlanParent::Plan(id) => id.uuid(),
        }),
        worker_id: plan.worker_id.map(|id| id.uuid()),
        edges: domain::plan_edges(events)
            .map(|edge| query_engine_ui::Edge {
                source: edge.source.uuid(),
                target: edge.target.uuid(),
            })
            .collect(),
    }
}

/// Returns the operator details with activity times relative to `epoch`.
/// Statistics retain their recorded order, including repeated names.
pub(crate) fn operator_to_ui(
    events: &impl OperatorEvents,
    active_span: Option<SpanUnixNanoSec>,
    epoch: TimeUnixNanoSec,
) -> query_engine_ui::Operator {
    let operator = domain::operator(events);
    let declaration = events.declaration();
    query_engine_ui::Operator {
        id: operator.id.uuid(),
        plan_id: operator.plan_id.map(|id| id.uuid()),
        parent_operator_ids: operator
            .parent_operator_ids
            .into_iter()
            .map(|id| id.uuid())
            .collect(),
        instance_name: declaration.map(|event| event.instance_name().clone()),
        operator_type_name: operator.operator_type_name.map(str::to_owned),
        custom_attributes: declaration
            .map(|event| event.custom_attributes().0.clone())
            .unwrap_or_default(),
        statistics: events
            .statistics()
            .map(|event| query_engine_ui::OperatorStatistics {
                custom_statistics: event
                    .custom_attributes()
                    .iter()
                    .map(quantity::operator_statistic)
                    .collect(),
            }),
        active_span: active_span.and_then(|span| span.try_to_secs_relative(epoch).ok()),
    }
}

/// Returns the port details for the UI, including any recorded statistics.
pub(crate) fn port_to_ui(events: &impl PortEvents) -> query_engine_ui::Port {
    let port = domain::port(events);
    query_engine_ui::Port {
        id: port.id.uuid(),
        operator_id: port.operator_id.map(|id| id.uuid()),
        instance_name: events
            .declaration()
            .map(|event| event.instance_name().clone()),
        statistics: events
            .statistics()
            .map(|event| query_engine_ui::PortStatistics {
                custom_statistics: event.custom_attributes().0.clone(),
            }),
    }
}

fn transition_attributes(event: TaskTransitionHandle<'_>) -> Vec<DynamicAttribute> {
    match event {
        TaskTransitionHandle::Queueing(event) => vec![DynamicAttribute::string(
            "instance_name",
            event.instance_name().as_str(),
        )],
        TaskTransitionHandle::Computing(event) => vec![
            DynamicAttribute::string("instance_name", event.instance_name().as_str()),
            DynamicAttribute::u64("input_bytes", *event.input_bytes()),
        ],
        _ => Vec::new(),
    }
}

impl Task<'_> {
    /// Returns a type-erased FSM for the UI, with transition times relative to `epoch`.
    pub fn try_to_ui_fsm(&self, epoch: TimeUnixNanoSec) -> Result<FiniteStateMachine> {
        let mut next_transitions = self.transitions().skip(1);
        let transitions = self
            .transitions()
            .map(|event| {
                let next = next_transitions.next();
                let mut derived_attributes = Vec::new();
                if let TaskTransitionHandle::Computing(computing) = event
                    && let Some(next) = &next
                {
                    let span_secs = (next.timestamp() - event.timestamp()) as f64 / 1e9;
                    if span_secs > 0.0 {
                        derived_attributes.push(DynamicAttribute::f64(
                            "bytes_per_sec",
                            *computing.input_bytes() as f64 / span_secs,
                        ));
                    }
                }
                FsmTransition {
                    name: event.name().to_owned(),
                    usages: next
                        .into_iter()
                        .flat_map(|_| claims(&event))
                        .map(|claim| FsmResourceUsage {
                            resource: claim.resource_id,
                            capacities: claim
                                .capacities
                                .into_iter()
                                .map(|capacity| {
                                    (capacity.capacity.to_owned(), Some(capacity.value))
                                })
                                .collect(),
                        })
                        .collect(),
                    timestamp: to_secs_relative(event.timestamp(), epoch),
                    attributes: transition_attributes(event),
                    derived_attributes,
                }
            })
            .collect();

        let instance_name = match self.transitions().next() {
            Some(TaskTransitionHandle::Queueing(event)) => event.instance_name().clone(),
            _ => String::new(),
        };
        Ok(FiniteStateMachine {
            id: EntityHandle::id(self).uuid(),
            type_name: Task::TYPE_NAME.to_owned(),
            instance_name,
            transitions,
        })
    }
}

#[cfg(test)]
mod tests {
    use quent_analyzer::{EntityStore, entity::native::NativeStore};
    use quent_dynamic_attributes::{DynamicAttribute, DynamicStruct};

    use super::*;

    #[test]
    fn ui_projection_preserves_producer_order_and_repeated_names() {
        let fields = vec![
            DynamicAttribute::u64("z", 3),
            DynamicAttribute::structure(
                "Work",
                DynamicStruct(vec![
                    DynamicAttribute::u64("second", 2),
                    DynamicAttribute::u64("first", 1),
                ]),
            ),
            DynamicAttribute::u64("z", 4),
        ];
        let events = NativeStore::<schema::Operator>::try_from_events([Event::new_now(
            Uuid::from_u128(1),
            schema::OperatorEvent::Statistics {
                custom_attributes: fields.clone().into(),
            },
        )])
        .unwrap();
        let operator = events.entity(Uuid::from_u128(1)).unwrap().unwrap();
        let ui = operator_to_ui(operator, None, TimeUnixNanoSec::default());
        let statistics = ui.statistics.unwrap().custom_statistics;
        assert_eq!(
            statistics
                .iter()
                .map(|s| s.value.key.as_str())
                .collect::<Vec<_>>(),
            vec!["z", "Work", "z"]
        );
        assert_eq!(
            statistics
                .iter()
                .map(|s| s.value.clone())
                .collect::<Vec<_>>(),
            fields
        );
    }
}
