// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_events::{Event, EventModel, EventPayload};
pub use quent_query_engine_analyzer::QueryEngineModel;
#[cfg(not(target_arch = "wasm32"))]
use quent_query_engine_analyzer::ui::{QuentViewer, ViewerEventStream};
use quent_query_engine_analyzer::{
    EngineEntity, OperatorEntity, PlanEntity, PortEntity, QueryEntity, WorkerEntity, entities,
    ui::UiAnalyzer,
};
use quent_query_engine_ui::{
    DataFlowTimelineBinned, OperatorFilter, QueryBundle, QueryEntities, QueryFilter,
};
use quent_ui::{
    fsm::{FiniteStateMachine, FsmTypeSelection},
    quantity::{CapacityKind, QuantitySpec},
    resource::{Resource, ResourceGroup, ResourceTypePresentation},
    timeline::{
        categorical::{
            CategoricalDecl, CategoricalSeries, CategoricalTimelineRequest, DimensionKeyDecl,
            MeasureDecl,
        },
        request::{
            BulkChunkedTimelineRequest, BulkTimelineRequest, EntityFilter, SingleTimelineRequest,
            TimelineRequest,
        },
        response::{
            BulkChunkedTimelinesResponse, BulkTimelinesResponse, BulkTimelinesResponseEntry,
            ResourceTimeline as UiResourceTimeline, ResourceTimelineBinned,
            ResourceTimelineBinnedByState, SingleTimelineResponse,
        },
    },
};
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use std::collections::HashMap as StdHashMap;
use std::sync::Arc;
use tracing::debug;

use quent_analyzer::EntityHandle;
#[cfg(not(target_arch = "wasm32"))]
use quent_analyzer::context::ContextInventory;
#[cfg(not(target_arch = "wasm32"))]
use quent_analyzer::event::{CombinedEventLoader, EventLoader, filesystem::Loader};
use quent_dynamic_attributes::DynamicValue;
use quent_query_engine_analyzer::{AnalyzerError, AnalyzerResult};
use quent_resource::analysis::categorical::{CategoricalKey, CategoricalTimelineBuilder};
use quent_resource::analysis::{
    ResourceTimeline, ResourceTimelineBuilder, ResourceTimelineByKey, ResourceTimelineByKeyBuilder,
};
use quent_time::{SpanNanoSec, TimeNanoSec, TimeUnixNanoSec, to_nanosecs, to_secs};
use uuid::Uuid;

pub use crate::boilerplate::Task;
use crate::boilerplate::engine_custom_attributes;
use crate::model::SimulatorModel;
use crate::schema::{Simulator, SimulatorEvent, SimulatorStore};

mod boilerplate;
mod error;
use error::SimulatorError;

pub mod model;
pub mod schema;
pub mod view;

/// Data-flow measure counting tasks residing in each (state, location) cell.
const MEASURE_TASKS: &str = "tasks";
/// Data-flow measure summing memory bytes held in each (state, location) cell.
const MEASURE_BYTES: &str = "bytes";
const QUANTITY_BYTES: &str = "bytes";
const QUANTITY_SECONDS: &str = "seconds";
const BYTE_OPERATOR_STATISTICS: &[&str] = &[
    "average_partition_size_bytes",
    "avg_key_length_bytes",
    "bloom_filter_size_bytes",
    "build_side_bytes",
    "bytes_read",
    "bytes_written",
    "hash_table_size_bytes",
    "input_bytes",
    "network_bytes_sent",
    "output_bytes",
    "peak_memory_bytes",
    "per_file_bytes_read",
    "probe_side_bytes",
    "spill_bytes",
];
const SECOND_OPERATOR_STATISTICS: &[&str] = &[
    "build_time_ns",
    "cpu_time_ns",
    "decompress_time_ns",
    "flush_time_ns",
    "hash_time_ns",
    "io_wait_ns",
    "merge_time_ns",
    "network_time_ns",
    "partition_time_ns",
    "predicate_filter_time_ns",
    "probe_time_ns",
    "serialization_time_ns",
    "wall_time_ns",
];
/// Data-flow dimension key for states that hold no memory resource.
const DIMENSION_NONE: &str = "none";
const MEMORY_TYPE_NAMES: &[&str] = &["host_memory", "gpu_memory"];

fn operator_statistic_quantity(name: &str) -> Option<&'static str> {
    BYTE_OPERATOR_STATISTICS
        .contains(&name)
        .then_some(QUANTITY_BYTES)
}

fn scale_operator_statistic(name: &str, value: &Option<DynamicValue>) -> Option<DynamicValue> {
    if !SECOND_OPERATOR_STATISTICS.contains(&name) {
        return None;
    }
    match value {
        Some(DynamicValue::U64(nanoseconds)) => {
            let seconds = *nanoseconds as f64 / 1_000_000_000.0;
            Some(DynamicValue::F64(seconds))
        }
        _ => None,
    }
}

fn scaled_operator_statistic_name(name: String) -> String {
    name.strip_suffix("_ns").unwrap_or(&name).to_owned()
}

fn quantity_specs() -> StdHashMap<String, QuantitySpec> {
    [
        ("capacity_bytes".into(), QuantitySpec::bytes()),
        (QUANTITY_BYTES.into(), QuantitySpec::bytes()),
        (QUANTITY_SECONDS.into(), QuantitySpec::seconds()),
        ("unit".into(), QuantitySpec::unit()),
    ]
    .into()
}

pub struct SimulatorUiAnalyzer {
    pub model: SimulatorModel,
}

/// `quent-open` viewer entry for the simulator model: renders [`SimulatorEvent`]
/// streams with [`SimulatorUiAnalyzer`]. The required `Viewer` path
/// `quent-open` names when building a viewer for this analyzer's models.
#[cfg(not(target_arch = "wasm32"))]
pub struct Viewer;

#[cfg(not(target_arch = "wasm32"))]
impl QuentViewer for Viewer {
    type Analyzer = SimulatorUiAnalyzer;

    fn context_inventory(dir: &std::path::Path) -> quent_io::ImporterResult<ContextInventory> {
        let (context_id, root) = context_location(dir)?;
        let store = Loader::<Simulator>::try_new(
            root,
            quent_analyzer::context::ContextSet::one(context_id),
        )
        .map_err(quent_io::ImporterError::other)?;
        let engine_ids = EventLoader::<schema::Engine>::events(&store)
            .map_err(quent_io::ImporterError::other)?
            .map(|event| event.map(|event| event.id))
            .collect::<Result<HashSet<_>, _>>()
            .map_err(quent_io::ImporterError::other)?;
        let worker_analysis_target_ids = EventLoader::<schema::Worker>::events(&store)
            .map_err(quent_io::ImporterError::other)?
            .filter_map(|event| match event {
                Ok(Event {
                    data:
                        schema::WorkerEvent::Init {
                            parent_engine_id, ..
                        },
                    ..
                }) => Some(Ok(parent_engine_id.target)),
                Ok(_) => None,
                Err(error) => Some(Err(error)),
            })
            .collect::<Result<HashSet<_>, _>>()
            .map_err(quent_io::ImporterError::other)?;

        Ok(ContextInventory {
            analysis_target_ids: engine_ids
                .into_iter()
                .chain(worker_analysis_target_ids)
                .collect(),
        })
    }

    fn import_events(
        dir: &std::path::Path,
    ) -> quent_io::ImporterResult<ViewerEventStream<Self::Analyzer>> {
        let (context_id, root) = context_location(dir)?;
        let events = Loader::<Simulator>::try_new(
            root,
            quent_analyzer::context::ContextSet::one(context_id),
        )
        .map_err(quent_io::ImporterError::other)?
        .combined_events()
        .map_err(quent_io::ImporterError::other)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(quent_io::ImporterError::other)?;
        Ok(Box::new(events.into_iter()))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn context_location(dir: &std::path::Path) -> quent_io::ImporterResult<(Uuid, &std::path::Path)> {
    let invalid_path = || {
        quent_io::ImporterError::other(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("context directory must end in a UUID: {}", dir.display()),
        ))
    };
    let context_id = dir
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| Uuid::parse_str(name).ok())
        .ok_or_else(invalid_path)?;
    let root = dir.parent().ok_or_else(invalid_path)?;
    Ok((context_id, root))
}

struct PlainBuilderSlot<'a> {
    entry_id: String,
    config_idx: usize,
    builder: ResourceTimelineBuilder<'a>,
    resource_id_filter: Arc<HashSet<Uuid>>,
    operator_ids: Arc<HashSet<Uuid>>,
}

struct PerStateBuilderSlot<'a> {
    entry_id: String,
    config_idx: usize,
    builder: ResourceTimelineByKeyBuilder<'a, &'a str>,
    resource_id_filter: Arc<HashSet<Uuid>>,
    operator_ids: Arc<HashSet<Uuid>>,
}

struct PlainEntry<'a> {
    entry_id: String,
    builder: ResourceTimelineBuilder<'a>,
    resource_id_filter: HashSet<Uuid>,
    operator_ids: HashSet<Uuid>,
}

struct PerStateEntry<'a> {
    entry_id: String,
    builder: ResourceTimelineByKeyBuilder<'a, &'a str>,
    resource_id_filter: HashSet<Uuid>,
    operator_ids: HashSet<Uuid>,
}

fn entity_span(entity: &impl EntityHandle) -> Result<SpanNanoSec, quent_time::TimeError> {
    SpanNanoSec::try_new(entity.earliest_timestamp(), entity.latest_timestamp())
}

impl UiAnalyzer for SimulatorUiAnalyzer {
    type Event = SimulatorEvent;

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
        let model = SimulatorModel::try_new(engine_id, store)?;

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

    fn query_bundle(&self, query_id: Uuid) -> AnalyzerResult<QueryBundle> {
        debug!("constructing view");
        // TODO(johanpel): A query view could be cached in an analyzer so
        // subsequent calls into the analyzer for that query could benefit from
        // it.
        let view = self.model.query_view(query_id)?;
        let query = self.model.lookup::<schema::Query>(query_id)?;
        let start_time_unix_ns = view.query_epoch(query_id)?;
        let duration_s = to_secs(entity_span(&query)?.duration());
        let epoch = view.query_epoch(query_id)?;

        debug!("converting query engine model entities");
        let engine = EngineEntity::to_ui(&view.engine()?)?;
        let query = query.to_ui()?;
        let workers = view
            .iter::<schema::Worker>()?
            .map(|w| (w.id().uuid(), w.to_ui(epoch)))
            .collect();
        let plans = view
            .iter::<schema::Plan>()?
            .map(|p| (p.id().uuid(), p.to_ui()))
            .collect();
        let operators = view
            .iter::<schema::Operator>()?
            .map(|operator| {
                let mut ui_operator = operator.to_ui(epoch);
                if let Some(statistics) = &mut ui_operator.statistics {
                    statistics.custom_statistics =
                        std::mem::take(&mut statistics.custom_statistics)
                            .into_iter()
                            .map(|mut statistic| {
                                let name = statistic.value.key.clone();
                                let name = if let Some(value) =
                                    scale_operator_statistic(&name, &statistic.value.value)
                                {
                                    statistic.value.value = Some(value);
                                    statistic.quantity = Some(QUANTITY_SECONDS.to_owned());
                                    scaled_operator_statistic_name(name)
                                } else {
                                    statistic.quantity =
                                        operator_statistic_quantity(&name).map(str::to_owned);
                                    name
                                };
                                statistic.value.key = name;
                                statistic
                            })
                            .collect();
                }
                (operator.id().uuid(), ui_operator)
            })
            .collect();
        let ports = view
            .iter::<schema::Port>()?
            .map(|p| (p.id().uuid(), p.to_ui(epoch)))
            .collect();
        let unique_operator_names = view
            .iter::<schema::Operator>()?
            .filter_map(|v| v.operator_type_name().map(|s| s.to_owned()))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();

        debug!("converting simulator model entities");
        let resources = self
            .model
            .resources()
            .map(|(id, type_name)| {
                let parent_group_id = self.model.parent_id(id).ok_or_else(|| {
                    AnalyzerError::Validation(format!("resource {id} is the Reference Tree root"))
                })?;
                Ok((
                    id,
                    Resource {
                        id,
                        type_name: type_name.to_owned(),
                        instance_name: self
                            .model
                            .resource_instance_name(id)
                            .unwrap_or_default()
                            .to_owned(),
                        parent_group_id,
                    },
                ))
            })
            .collect::<AnalyzerResult<_>>()?;
        let resource_types = [
            ("host_memory", schema::HostMemoryEvent::NAME, QUANTITY_BYTES),
            ("storage", schema::StorageEvent::NAME, QUANTITY_BYTES),
            ("gpu_memory", schema::GpuMemoryEvent::NAME, QUANTITY_BYTES),
            (
                "task_executor_thread",
                schema::TaskExecutorThreadEvent::NAME,
                "unit",
            ),
            (
                "storage_channel",
                schema::StorageChannelEvent::NAME,
                QUANTITY_BYTES,
            ),
            (
                "pcie_channel",
                schema::PcieChannelEvent::NAME,
                QUANTITY_BYTES,
            ),
            (
                "network_channel",
                schema::NetworkChannelEvent::NAME,
                QUANTITY_BYTES,
            ),
        ]
        .into_iter()
        .map(|(key, schema_path, quantity)| {
            let resource_type = &self.model.resource_types[key];
            (
                key.to_owned(),
                ResourceTypePresentation {
                    schema_path: schema_path.to_owned(),
                    capacity_quantities: [(quantity.to_owned(), quantity.to_owned())].into(),
                    display_order: std::iter::once(FsmTypeSelection::All)
                        .chain(
                            resource_type
                                .used_by()
                                .iter()
                                .map(|name| FsmTypeSelection::Type(name.to_string())),
                        )
                        .collect(),
                },
            )
        })
        .collect();
        let resource_groups = self
            .model
            .resource_groups()
            .map(|(id, type_name)| {
                (
                    id,
                    ResourceGroup {
                        id,
                        type_name: type_name.to_owned(),
                        instance_name: self
                            .model
                            .resource_scope_instance_name(id)
                            .unwrap_or_default()
                            .to_owned(),
                        parent_group_id: self.model.parent_id(id),
                    },
                )
            })
            .collect();
        let resource_group_types = self
            .model
            .resource_group_types
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();

        let recorded_fsm_paths = view
            .has_tasks()
            .then(|| schema::TaskEvent::NAME.to_owned())
            .into_iter()
            .collect();

        let entities = QueryEntities {
            engine,
            query,
            workers,
            plans,
            operators,
            ports,
            resource_types,
            resources,
            resource_groups,
            resource_group_types,
            recorded_fsm_paths,
        };

        debug!("deriving plan tree");
        let plan_tree = view.plan_tree(query_id)?.to_ui();

        debug!("deriving resource tree");
        let resource_tree = self.model.resource_tree_ui(&view.visible)?;

        Ok(QueryBundle {
            query_id,
            entities,
            plan_tree,
            resource_tree,
            unique_operator_names,
            quantity_specs: quantity_specs(),
            start_time_unix_ns,
            duration_s,
            schema: Simulator::schema(),
        })
    }

    fn query_engine_model(&self) -> &impl QueryEngineModel<'_> {
        &self.model
    }

    fn list_entities(
        &self,
        request: quent_ui::entities::request::EntityListRequest<QueryFilter, OperatorFilter>,
    ) -> AnalyzerResult<quent_query_engine_ui::EntityListResponse> {
        let query_id = request.app_params.query_id;
        let epoch = self.query_engine_model().query_epoch(query_id)?;
        let entry = request.entry;
        let window = entry.window.try_into_span(epoch)?;
        let scope = entry
            .filter
            .scope
            .as_ref()
            .map(|scope| self.model.resolve_scope(scope))
            .transpose()?;
        let operator_ids = entry.application.operator_ids.into_iter().collect();

        // Restrict candidates to the requested query: a task belongs to a query
        // iff its operator is one of that query's operators. Without this, tasks
        // from a different query sharing a resource and overlapping the window
        // would leak in.
        let query_operators: HashSet<Uuid> = self
            .model
            .query_view(query_id)?
            .iter::<schema::Operator>()?
            .map(|operator| operator.id().uuid())
            .collect();

        entities::list_entities(
            self.model
                .store
                .entities::<schema::Task>()?
                .filter(|entity| {
                    Task::new(entity).operator_id().is_some_and(|op| {
                        query_operators.contains(&op) && operator_matches(&operator_ids, Some(op))
                    })
                }),
            Task::TYPE_NAME,
            |entity| {
                Task::new(entity)
                    .usages()
                    .map(|(_, span, claim)| (claim.resource_id, span))
            },
            |entity| Task::new(entity).operator_id(),
            |entity, epoch| Task::new(entity).try_to_ui_fsm(epoch),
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

    // TODO(johanpel): consider re-using the bulk request API with a single entry for requests like this.
    fn single_resource_timeline(
        &self,
        request: SingleTimelineRequest<QueryFilter, OperatorFilter>,
    ) -> AnalyzerResult<SingleTimelineResponse> {
        // TODO(johanpel): we may want to sanity-check whether the requested
        // resource/group is actually in the resource tree for a given query.

        // Calculate this ASAP to help fail quickly.
        let epoch = self
            .query_engine_model()
            .query_epoch(request.app_params.query_id)?;
        let config = request.entry.config().try_into_binned_span(epoch)?;
        let config_secs = config.try_to_secs_relative(epoch)?;

        match request.entry {
            TimelineRequest::Resource(req) => {
                let resource_type = self.model.resource_type_of(req.resource_id)?;
                let long_entities_threshold = req.long_entities_threshold_s.map(to_nanosecs);
                let operator_ids: HashSet<Uuid> =
                    req.application.operator_ids.into_iter().collect();

                if req.entity_filter.entity_type_name.is_some() {
                    let mut builder = ResourceTimelineByKeyBuilder::try_new(
                        resource_type.capacities,
                        config,
                        long_entities_threshold,
                    )?;
                    // This application only has Task FSM
                    self.populate_keyed_builder(
                        &mut builder,
                        self.entities_filtered(req.entity_filter, operator_ids, config.span)?,
                        |id| id == req.resource_id,
                    )?;
                    Ok(SingleTimelineResponse {
                        config: config_secs,
                        data: self.timeline_to_ui_keyed(builder.build(), epoch)?,
                    })
                } else {
                    let mut builder = ResourceTimelineBuilder::try_new(
                        resource_type.capacities,
                        config,
                        long_entities_threshold,
                    )?;

                    for task in
                        self.entities_filtered(req.entity_filter, operator_ids, config.span)?
                    {
                        for (_, span, claim) in task
                            .usages()
                            .filter(|(_, _, claim)| claim.resource_id == req.resource_id)
                        {
                            builder
                                .try_push(task.id().uuid(), span, claim.capacities)
                                .map_err(AnalyzerError::from_source)?;
                        }
                    }
                    Ok(SingleTimelineResponse {
                        config: config_secs,
                        data: self.timeline_to_ui(builder.build(), epoch)?,
                    })
                }
            }
            TimelineRequest::ResourceGroup(req) => {
                let resource_type = self.model.resource_type(&req.resource_type_name)?;
                let long_entities_threshold = req.long_entities_threshold_s.map(to_nanosecs);

                let resource_ids = self.model.resource_ids_of_type(
                    req.resource_group_id,
                    resource_type.name,
                    None,
                )?;

                if req.entity_filter.entity_type_name.is_some() {
                    let mut builder = ResourceTimelineByKeyBuilder::try_new(
                        resource_type.capacities,
                        config,
                        long_entities_threshold,
                    )?;
                    self.populate_keyed_builder(
                        &mut builder,
                        self.entities_filtered(
                            req.entity_filter,
                            req.app_params.operator_ids.into_iter().collect(),
                            config.span,
                        )?,
                        |id| resource_ids.contains(&id),
                    )?;
                    Ok(SingleTimelineResponse {
                        config: config_secs,
                        data: self.timeline_to_ui_keyed(builder.build(), epoch)?,
                    })
                } else {
                    let mut builder = ResourceTimelineBuilder::try_new(
                        resource_type.capacities,
                        config,
                        long_entities_threshold,
                    )?;
                    for task in self.entities_filtered(
                        req.entity_filter,
                        req.app_params.operator_ids.into_iter().collect(),
                        config.span,
                    )? {
                        for (_, span, claim) in task
                            .usages()
                            .filter(|(_, _, claim)| resource_ids.contains(&claim.resource_id))
                        {
                            builder
                                .try_push(task.id().uuid(), span, claim.capacities)
                                .map_err(AnalyzerError::from_source)?;
                        }
                    }
                    Ok(SingleTimelineResponse {
                        config: config_secs,
                        data: self.timeline_to_ui(builder.build(), epoch)?,
                    })
                }
            }
        }
    }

    fn bulk_resource_timeline(
        &self,
        request: BulkTimelineRequest<QueryFilter, OperatorFilter>,
    ) -> AnalyzerResult<BulkTimelinesResponse> {
        // Calculate this ASAP to help fail quickly.
        let epoch = self
            .query_engine_model()
            .query_epoch(request.app_params.query_id)?;

        // Construct a query view.
        let view = self.model.query_view(request.app_params.query_id)?;
        // Prepare resource tree, we'll re-use this as it is potentially
        // expensive to build for every entry.

        // Prepare builders, resource id filters, and operator filters, one for
        // each bulk entry. After populating this, we'll build a reverse index,
        // that maps a resource_id to a list of indices in these vecs, for which
        // that resource's usages are relevant.
        let mut plain_builders: Vec<PlainEntry<'_>> = Vec::new();

        // Prepare them also for keyed builders (building by state).
        let mut per_state_builders: Vec<PerStateEntry<'_>> = Vec::new();

        for (entry_id, entry) in request.entries {
            let entry_config = entry.config().try_into_binned_span(epoch)?;
            let BulkEntryPrep {
                resource_type,
                resource_id_filter,
                entity_filter,
                operator_ids,
                long_entities_threshold,
            } = self.try_prepare_bulk_entry(entry, &view.visible)?;
            if entity_filter.entity_type_name.is_some() {
                per_state_builders.push(PerStateEntry {
                    entry_id,
                    builder: ResourceTimelineByKeyBuilder::try_new(
                        resource_type.capacities,
                        entry_config,
                        long_entities_threshold,
                    )?,
                    resource_id_filter,
                    operator_ids,
                });
            } else {
                plain_builders.push(PlainEntry {
                    entry_id,
                    builder: ResourceTimelineBuilder::try_new(
                        resource_type.capacities,
                        entry_config,
                        long_entities_threshold,
                    )?,
                    resource_id_filter,
                    operator_ids,
                });
            }
        }

        // Build reverse index so given the id of an entry in the request, we
        // can quickly look up all builders associated with the entry into which
        // we can push a usage.
        //
        // This is more efficient than going over all usages for each builder,
        // since the number of usages is typically going to be MUCH larger than
        // the number of builders.
        let plain_index: HashMap<Uuid, Vec<usize>> = plain_builders
            .iter()
            .enumerate()
            .flat_map(|(builders_index, entry)| {
                entry
                    .resource_id_filter
                    .iter()
                    .map(move |&resource_id| (resource_id, builders_index))
            })
            .fold(
                HashMap::default(),
                |mut acc, (resource_id, builders_index)| {
                    acc.entry(resource_id).or_default().push(builders_index);
                    acc
                },
            );
        let per_state_index: HashMap<Uuid, Vec<usize>> = per_state_builders
            .iter()
            .enumerate()
            .flat_map(|(builders_index, entry)| {
                entry
                    .resource_id_filter
                    .iter()
                    .map(move |&resource_id| (resource_id, builders_index))
            })
            .fold(
                HashMap::default(),
                |mut acc, (resource_id, builders_index)| {
                    acc.entry(resource_id).or_default().push(builders_index);
                    acc
                },
            );

        // Iterate over all usages once and push any usages of resources in our
        // lookup table to their respective builders. For now we only have
        // tasks.
        for task in self.model.tasks()? {
            let task_operator_id = task.operator_id();
            for (state_name, span, claim) in task.usages() {
                let resource_id = claim.resource_id;
                if let Some(builder_indices) = plain_index.get(&resource_id) {
                    for &builder_idx in builder_indices {
                        let entry = &mut plain_builders[builder_idx];
                        if operator_matches(&entry.operator_ids, task_operator_id) {
                            plain_builders[builder_idx]
                                .builder
                                .try_push(task.id().uuid(), span, claim.capacities.iter().copied())
                                .map_err(AnalyzerError::from_source)?;
                        }
                    }
                }

                if let Some(builder_indices) = per_state_index.get(&resource_id) {
                    for &builder_idx in builder_indices {
                        let entry = &mut per_state_builders[builder_idx];
                        if operator_matches(&entry.operator_ids, task_operator_id) {
                            per_state_builders[builder_idx]
                                .builder
                                .try_push(
                                    state_name,
                                    task.id().uuid(),
                                    span,
                                    claim.capacities.iter().copied(),
                                )
                                .map_err(AnalyzerError::from_source)?;
                        }
                    }
                }
            }
        }

        // Collect results for all requests.
        let mut entries = std::collections::HashMap::default();
        for entry in plain_builders {
            let built = entry.builder.build();
            let config = built.config.try_to_secs_relative(epoch)?;
            entries.insert(
                entry.entry_id,
                BulkTimelinesResponseEntry::Ok {
                    message: String::new(),
                    config,
                    data: self.timeline_to_ui(built, epoch)?,
                },
            );
        }
        for entry in per_state_builders {
            let built = entry.builder.build();
            let config = built.config.try_to_secs_relative(epoch)?;
            entries.insert(
                entry.entry_id,
                BulkTimelinesResponseEntry::Ok {
                    message: String::new(),
                    config,
                    data: self.timeline_to_ui_keyed(built, epoch)?,
                },
            );
        }

        Ok(BulkTimelinesResponse { entries })
    }

    fn bulk_chunked_resource_timeline(
        &self,
        request: BulkChunkedTimelineRequest<QueryFilter, OperatorFilter>,
    ) -> AnalyzerResult<BulkChunkedTimelinesResponse> {
        let epoch = self
            .query_engine_model()
            .query_epoch(request.app_params.query_id)?;
        let view = self.model.query_view(request.app_params.query_id)?;

        let n_configs = request.configs.len();

        let mut plain_builders: Vec<PlainBuilderSlot<'_>> =
            Vec::with_capacity(request.entries.len() * n_configs);
        let mut per_state_builders: Vec<PerStateBuilderSlot<'_>> =
            Vec::with_capacity(request.entries.len() * n_configs);

        // Per-entry prep runs once; the builders for that entry's N configs all share it.
        for (entry_id, entry) in &request.entries {
            let BulkEntryPrep {
                resource_type,
                resource_id_filter,
                entity_filter,
                operator_ids,
                long_entities_threshold,
            } = self.try_prepare_bulk_entry(entry.clone(), &view.visible)?;

            // Wrap the filters once so per-config slots share one allocation.
            let resource_id_filter = Arc::new(resource_id_filter);
            let operator_ids = Arc::new(operator_ids);

            for (config_idx, config) in request.configs.iter().enumerate() {
                let entry_config = config.try_into_binned_span(epoch)?;
                if entity_filter.entity_type_name.is_some() {
                    per_state_builders.push(PerStateBuilderSlot {
                        entry_id: entry_id.clone(),
                        config_idx,
                        builder: ResourceTimelineByKeyBuilder::try_new(
                            resource_type.capacities,
                            entry_config,
                            long_entities_threshold,
                        )?,
                        resource_id_filter: Arc::clone(&resource_id_filter),
                        operator_ids: Arc::clone(&operator_ids),
                    });
                } else {
                    plain_builders.push(PlainBuilderSlot {
                        entry_id: entry_id.clone(),
                        config_idx,
                        builder: ResourceTimelineBuilder::try_new(
                            resource_type.capacities,
                            entry_config,
                            long_entities_threshold,
                        )?,
                        resource_id_filter: Arc::clone(&resource_id_filter),
                        operator_ids: Arc::clone(&operator_ids),
                    });
                }
            }
        }

        let plain_index: HashMap<Uuid, Vec<usize>> = plain_builders
            .iter()
            .enumerate()
            .flat_map(|(builder_idx, slot)| {
                slot.resource_id_filter
                    .iter()
                    .map(move |&resource_id| (resource_id, builder_idx))
            })
            .fold(HashMap::default(), |mut acc, (resource_id, builder_idx)| {
                acc.entry(resource_id).or_default().push(builder_idx);
                acc
            });
        let per_state_index: HashMap<Uuid, Vec<usize>> = per_state_builders
            .iter()
            .enumerate()
            .flat_map(|(builder_idx, slot)| {
                slot.resource_id_filter
                    .iter()
                    .map(move |&resource_id| (resource_id, builder_idx))
            })
            .fold(HashMap::default(), |mut acc, (resource_id, builder_idx)| {
                acc.entry(resource_id).or_default().push(builder_idx);
                acc
            });

        // Single pass over all tasks/usages — the dominant cost — dispatched to
        // every matching (entry, config) builder. Builders filter by their own
        // span internally, so out-of-window usages are no-ops.
        for task in self.model.tasks()? {
            let task_operator_id = task.operator_id();
            for (state_name, span, claim) in task.usages() {
                let resource_id = claim.resource_id;
                if let Some(builder_indices) = plain_index.get(&resource_id) {
                    for &builder_idx in builder_indices {
                        let slot = &plain_builders[builder_idx];
                        if operator_matches(&slot.operator_ids, task_operator_id) {
                            plain_builders[builder_idx]
                                .builder
                                .try_push(task.id().uuid(), span, claim.capacities.iter().copied())
                                .map_err(AnalyzerError::from_source)?;
                        }
                    }
                }
                if let Some(builder_indices) = per_state_index.get(&resource_id) {
                    for &builder_idx in builder_indices {
                        let slot = &per_state_builders[builder_idx];
                        if operator_matches(&slot.operator_ids, task_operator_id) {
                            per_state_builders[builder_idx]
                                .builder
                                .try_push(
                                    state_name,
                                    task.id().uuid(),
                                    span,
                                    claim.capacities.iter().copied(),
                                )
                                .map_err(AnalyzerError::from_source)?;
                        }
                    }
                }
            }
        }

        // Reassemble per-entry Vec aligned with `request.configs` order. Slots
        // start as `None` and must all be filled by the end — every (entry,
        // config_idx) had a builder, and every builder produces an `Ok`.
        let mut slots: HashMap<String, Vec<Option<BulkTimelinesResponseEntry>>> = request
            .entries
            .keys()
            .map(|k| (k.clone(), (0..n_configs).map(|_| None).collect()))
            .collect();

        for slot in plain_builders {
            let built = slot.builder.build();
            let config = built.config.try_to_secs_relative(epoch)?;
            let resp = BulkTimelinesResponseEntry::Ok {
                message: String::new(),
                config,
                data: self.timeline_to_ui(built, epoch)?,
            };
            slots.get_mut(&slot.entry_id).unwrap_or_else(|| {
                panic!("known key, instead found unknown key {}", slot.entry_id)
            })[slot.config_idx] = Some(resp);
        }
        for slot in per_state_builders {
            let built = slot.builder.build();
            let config = built.config.try_to_secs_relative(epoch)?;
            let resp = BulkTimelinesResponseEntry::Ok {
                message: String::new(),
                config,
                data: self.timeline_to_ui_keyed(built, epoch)?,
            };
            slots.get_mut(&slot.entry_id).unwrap_or_else(|| {
                panic!("known key, instead found unknown key {}", slot.entry_id)
            })[slot.config_idx] = Some(resp);
        }

        let entries = slots
            .into_iter()
            .map(|(k, v)| {
                let v = v
                    .into_iter()
                    .map(|opt| {
                        opt.ok_or_else(|| {
                            SimulatorError::BrokenImpl("chunked bulk: missing builder slot").into()
                        })
                    })
                    .collect::<AnalyzerResult<Vec<_>>>()?;
                Ok((k, v))
            })
            .collect::<AnalyzerResult<std::collections::HashMap<_, _>>>()?;

        Ok(BulkChunkedTimelinesResponse { entries })
    }

    fn data_flow_timeline(
        &self,
        request: CategoricalTimelineRequest<QueryFilter>,
    ) -> AnalyzerResult<DataFlowTimelineBinned> {
        let query_id = request.app_params.query_id;
        let epoch = self.query_engine_model().query_epoch(query_id)?;
        let config = request.config.try_into_binned_span(epoch)?;

        // Which of the declared measures to compute; empty means all. Any
        // unknown name is an error, even alongside valid ones — silently
        // ignoring it would hide client typos.
        if let Some(unknown) = request
            .measures
            .iter()
            .find(|m| *m != MEASURE_TASKS && *m != MEASURE_BYTES)
        {
            return Err(SimulatorError::InvalidArgument(format!(
                "unknown measure '{unknown}'; declared measures are '{MEASURE_TASKS}' and '{MEASURE_BYTES}'"
            )).into());
        }
        let want =
            |name: &str| request.measures.is_empty() || request.measures.iter().any(|m| m == name);
        let want_tasks = want(MEASURE_TASKS);
        let want_bytes = want(MEASURE_BYTES);

        let query_view = self.model.query_view(query_id)?;
        let operator_series: HashMap<Uuid, Vec<Uuid>> = query_view
            .iter::<schema::Operator>()?
            .map(|operator| {
                let parent_operator_ids = operator.parent_operator_ids();
                let mut series = Vec::with_capacity(1 + parent_operator_ids.len());
                series.push(operator.id().uuid());
                series.extend(parent_operator_ids);
                series.sort_unstable();
                series.dedup();
                (operator.id().uuid(), series)
            })
            .collect();

        // The dimension of the distribution is where a task's data resides:
        // the instance name of the memory-typed resource its state uses, or
        // `DIMENSION_NONE` for states that hold no memory.
        let memory_names: HashMap<Uuid, String> = self
            .model
            .resources()
            .filter(|&(_, name)| MEMORY_TYPE_NAMES.contains(&name))
            .filter_map(|(id, _)| {
                self.model
                    .resource_instance_name(id)
                    .map(|name| (id, name.to_owned()))
            })
            .collect();

        // The no-memory sentinel must never collide with a real resource
        // name; grow it until it is unique among memory instance names.
        let mut none_key = DIMENSION_NONE.to_owned();
        while memory_names.values().any(|name| name == &none_key) {
            none_key.push('_');
        }
        // Dimension keys actually observed for this query's tasks; the decl
        // advertises only these (not every memory in the engine model).
        let mut present_dimensions: HashSet<&str> = HashSet::default();

        let mut builder = CategoricalTimelineBuilder::new(config);
        for task in self.model.tasks()? {
            let Some(operator_id) = task.operator_id() else {
                continue;
            };
            let Some(series_ids) = operator_series.get(&operator_id) else {
                continue;
            };
            for state in task.states() {
                let usages = crate::boilerplate::claims(state.opening_transition());
                let span = state.span();
                let state = state.name();
                let memory_usage = usages
                    .iter()
                    .find(|u| memory_names.contains_key(&u.resource_id));
                let dimension =
                    memory_usage.map_or(none_key.as_str(), |u| &memory_names[&u.resource_id]);
                if want_tasks {
                    present_dimensions.insert(dimension);
                    for &series in series_ids {
                        builder.push(
                            CategoricalKey {
                                series,
                                measure: MEASURE_TASKS,
                                state,
                                dimension,
                            },
                            span,
                            1.0,
                        );
                    }
                }
                if want_bytes {
                    let bytes: u64 = memory_usage
                        .map(|u| {
                            u.capacities
                                .iter()
                                .filter(|capacity| capacity.capacity == "bytes")
                                .map(|c| c.value)
                                .sum()
                        })
                        .unwrap_or(0);
                    if bytes > 0 {
                        present_dimensions.insert(dimension);
                        for &series in series_ids {
                            builder.push(
                                CategoricalKey {
                                    series,
                                    measure: MEASURE_BYTES,
                                    state,
                                    dimension,
                                },
                                span,
                                bytes as f64,
                            );
                        }
                    }
                }
            }
        }

        // Pivot the flat aggregation into per-operator nested series. All-zero
        // series (e.g. from zero-duration states) are omitted; the protocol
        // treats absent entries as all-zero bins.
        let mut operators: StdHashMap<Uuid, CategoricalSeries> = StdHashMap::new();
        for (key, bins) in builder.build().data {
            if bins.iter().all(|v| *v == 0.0) {
                continue;
            }
            operators
                .entry(key.series)
                .or_default()
                .values
                .entry(key.measure.to_owned())
                .or_default()
                .entry(key.state.to_owned())
                .or_default()
                .insert(key.dimension.to_owned(), bins);
        }

        let has_none = present_dimensions.remove(none_key.as_str());
        let mut memory_instance_names: Vec<&str> = present_dimensions.into_iter().collect();
        memory_instance_names.sort_unstable();
        let mut dimension_keys: Vec<DimensionKeyDecl> = memory_instance_names
            .into_iter()
            .map(|name| DimensionKeyDecl {
                key: name.to_owned(),
                display_name: name.to_owned(),
            })
            .collect();
        if has_none {
            dimension_keys.push(DimensionKeyDecl {
                key: none_key.clone(),
                display_name: "No data resident".to_owned(),
            });
        }

        let mut measures = Vec::new();
        if want_tasks {
            measures.push(MeasureDecl {
                name: MEASURE_TASKS.to_owned(),
                display_name: "Tasks".to_owned(),
                quantity: "unit".to_owned(),
                kind: CapacityKind::Occupancy,
            });
        }
        if want_bytes {
            measures.push(MeasureDecl {
                name: MEASURE_BYTES.to_owned(),
                display_name: "Resident bytes".to_owned(),
                quantity: "capacity_bytes".to_owned(),
                kind: CapacityKind::Occupancy,
            });
        }

        Ok(DataFlowTimelineBinned {
            config: config.try_to_secs_relative(epoch)?,
            decl: CategoricalDecl {
                entity_type_name: Task::TYPE_NAME.to_owned(),
                dimension_name: "Data location".to_owned(),
                dimension_keys,
                measures,
                default_measure: None,
            },
            operators,
        })
    }
}

impl SimulatorUiAnalyzer {
    /// Return an iterator over all tasks, filtered by time window and operator ids.
    fn entities_filtered(
        &self,
        entity_filter: EntityFilter,
        operator_ids: HashSet<Uuid>,
        time_window: SpanNanoSec,
    ) -> AnalyzerResult<impl Iterator<Item = Task<'_>> + '_> {
        if let Some(name) = entity_filter.entity_type_name
            && name != Task::TYPE_NAME
        {
            return Err(SimulatorError::InvalidArgument(format!(
                "{name} is not a known entity type in this model"
            ))
            .into());
        }
        Ok(self.model.tasks()?.filter(move |task| {
            operator_matches(&operator_ids, task.operator_id())
                && entity_span(task).is_ok_and(|span| span.intersects(&time_window))
        }))
    }

    /// Given a TimelineRequest figure out what are:
    /// - The resource_type
    /// - For groups, the set of resources to aggregate for.
    /// - Whether this is a request to split out usage per state.
    /// - What operator ID filter to apply.
    /// - What the threshold is for long entities.
    fn try_prepare_bulk_entry<'a>(
        &'a self,
        request: TimelineRequest<OperatorFilter>,
        visible: &HashSet<Uuid>,
    ) -> AnalyzerResult<BulkEntryPrep<'a>> {
        Ok(match request {
            TimelineRequest::Resource(r) => BulkEntryPrep {
                resource_type: self.model.resource_type_of(r.resource_id)?,
                resource_id_filter: [r.resource_id].into_iter().collect(),
                entity_filter: r.entity_filter,
                operator_ids: r.application.operator_ids.into_iter().collect(),
                long_entities_threshold: r.long_entities_threshold_s.map(to_nanosecs),
            },
            TimelineRequest::ResourceGroup(rg) => {
                let resource_type = self.model.resource_type(&rg.resource_type_name)?;
                let resource_ids = self.model.resource_ids_of_type(
                    rg.resource_group_id,
                    resource_type.name,
                    Some(visible),
                )?;
                BulkEntryPrep {
                    resource_type,
                    resource_id_filter: resource_ids,
                    entity_filter: rg.entity_filter,
                    operator_ids: rg.app_params.operator_ids.into_iter().collect(),
                    long_entities_threshold: rg.long_entities_threshold_s.map(to_nanosecs),
                }
            }
        })
    }

    /// Populate a keyed resource timeline builder with tasks.
    fn populate_keyed_builder<'a, 'task>(
        &self,
        builder: &mut ResourceTimelineByKeyBuilder<'a, &'a str>,
        tasks: impl Iterator<Item = Task<'task>>,
        resource_filter: impl Fn(Uuid) -> bool,
    ) -> AnalyzerResult<()> {
        for task in tasks {
            for (state_name, span, claim) in task.usages() {
                if resource_filter(claim.resource_id) {
                    builder
                        .try_push(
                            state_name,
                            task.id().uuid(),
                            span,
                            claim.capacities.iter().copied(),
                        )
                        .map_err(AnalyzerError::from_source)?;
                }
            }
        }
        Ok(())
    }

    /// Turn a list of entity ids into UI-compatible FSM data.
    fn task_entities_to_ui_fsm(
        &self,
        entity_ids: &[Uuid],
        epoch: TimeUnixNanoSec,
    ) -> AnalyzerResult<Vec<FiniteStateMachine>> {
        let mut fsms = Vec::new();
        for &id in entity_ids {
            if let Some(task) = self.model.task(id)? {
                fsms.push(task.try_to_ui_fsm(epoch)?);
            }
        }
        Ok(fsms)
    }

    /// Convert a timeline to a UI-compatible one.
    fn timeline_to_ui(
        &self,
        result: ResourceTimeline,
        epoch: TimeUnixNanoSec,
    ) -> AnalyzerResult<UiResourceTimeline> {
        let config = result.config.try_to_secs_relative(epoch)?;
        let capacities_values = result
            .data
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect();
        let long_fsms = self.task_entities_to_ui_fsm(&result.long_entities, epoch)?;
        Ok(UiResourceTimeline::Binned(ResourceTimelineBinned {
            config,
            capacities_values,
            long_fsms,
        }))
    }

    /// Convert a keyed timeline to a UI-compatible one.
    fn timeline_to_ui_keyed(
        &self,
        result: ResourceTimelineByKey<&str>,
        epoch: TimeUnixNanoSec,
    ) -> AnalyzerResult<UiResourceTimeline> {
        let config = result.config.try_to_secs_relative(epoch)?;
        let mut capacities_states_values = StdHashMap::new();
        for ((state_name, capacity_name), values) in result.data {
            capacities_states_values
                .entry(capacity_name.to_owned())
                .or_insert_with(StdHashMap::new)
                .insert(state_name.to_owned(), values);
        }
        let long_fsms = self.task_entities_to_ui_fsm(&result.long_entities, epoch)?;
        Ok(UiResourceTimeline::BinnedByState(
            ResourceTimelineBinnedByState {
                config,
                capacities_states_values,
                long_fsms,
            },
        ))
    }
}

/// Helper struct to build bulk timeline responses.
struct BulkEntryPrep<'a> {
    resource_type: &'a crate::model::ResourceType,
    resource_id_filter: HashSet<Uuid>,
    entity_filter: EntityFilter,
    operator_ids: HashSet<Uuid>,
    long_entities_threshold: Option<TimeNanoSec>,
}

/// True when `operator_ids` is empty (no filter) or contains `task_operator_id`.
fn operator_matches(operator_ids: &HashSet<Uuid>, task_operator_id: Option<Uuid>) -> bool {
    operator_ids.is_empty() || task_operator_id.is_some_and(|id| operator_ids.contains(&id))
}
