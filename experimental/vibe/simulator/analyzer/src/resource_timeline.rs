// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::collections::HashMap as StdHashMap;

use quent_analyzer::EntityHandle;
use quent_query_engine_analyzer::{AnalyzerError, AnalyzerResult, QueryEngineModel};
use quent_query_engine_ui::{OperatorFilter, QueryFilter};
use quent_resource::analysis::{
    CapacityDecl, ResourceTimeline, ResourceTimelineBuilder, ResourceTimelineByKey,
    ResourceTimelineByKeyBuilder, UnknownCapacity,
};
use quent_time::{SpanNanoSec, TimeNanoSec, TimeUnixNanoSec, to_nanosecs};
use quent_ui::{
    fsm::FiniteStateMachine,
    timeline::{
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
use uuid::Uuid;

use crate::{Task, entity_span, error::SimulatorError, model::SimulatorModel, operator_matches};

struct BulkEntry<B> {
    entry_id: String,
    builders: B,
    resource_id_filter: HashSet<Uuid>,
    operator_ids: HashSet<Uuid>,
}

pub(super) fn single(
    model: &SimulatorModel,
    request: SingleTimelineRequest<QueryFilter, OperatorFilter>,
) -> AnalyzerResult<SingleTimelineResponse> {
    let response = bulk(
        model,
        BulkTimelineRequest {
            app_params: request.app_params,
            entries: [(String::new(), request.entry)].into(),
        },
    )?;
    match response.entries.into_values().next() {
        Some(BulkTimelinesResponseEntry::Ok { config, data, .. }) => {
            Ok(SingleTimelineResponse { config, data })
        }
        Some(BulkTimelinesResponseEntry::Error { message }) => {
            Err(AnalyzerError::Validation(message))
        }
        None => Err(SimulatorError::BrokenImpl("missing timeline response").into()),
    }
}

pub(super) fn bulk(
    model: &SimulatorModel,
    request: BulkTimelineRequest<QueryFilter, OperatorFilter>,
) -> AnalyzerResult<BulkTimelinesResponse> {
    let query_id = request.app_params.query_id;
    let epoch = model.query_epoch(query_id)?;
    let visible = if request
        .entries
        .values()
        .any(|entry| matches!(entry, TimelineRequest::ResourceGroup(_)))
    {
        model
            .query_view(query_id.into())?
            .visible_resource_tree_ids()
    } else {
        HashSet::default()
    };

    let mut plain_entries = Vec::new();
    let mut per_state_entries = Vec::new();
    let mut window: Option<SpanNanoSec> = None;

    for (entry_id, entry) in request.entries {
        let entry_config = entry.config().try_into_binned_span(epoch)?;
        window = Some(window.map_or(entry_config.span, |span| span.extend(&entry_config.span)));
        let BulkEntryPrep {
            capacities,
            resource_id_filter,
            entity_filter,
            operator_ids,
            long_entities_threshold,
        } = try_prepare_bulk_entry(model, entry, &visible)?;
        if entity_filter.entity_type_name.is_some() {
            per_state_entries.push(BulkEntry {
                entry_id,
                builders: [ResourceTimelineByKeyBuilder::try_new(
                    capacities,
                    entry_config,
                    long_entities_threshold,
                )?],
                resource_id_filter,
                operator_ids,
            });
        } else {
            plain_entries.push(BulkEntry {
                entry_id,
                builders: [ResourceTimelineBuilder::try_new(
                    capacities,
                    entry_config,
                    long_entities_threshold,
                )?],
                resource_id_filter,
                operator_ids,
            });
        }
    }

    if let Some(window) = window {
        let tasks = model
            .tasks()?
            .filter(|task| entity_span(task).is_ok_and(|span| span.intersects(&window)));
        populate_bulk_entries(&mut plain_entries, &mut per_state_entries, tasks)?;
    }

    let mut entries = std::collections::HashMap::default();
    for entry in plain_entries {
        let [builder] = entry.builders;
        let built = builder.build();
        let config = built.config.try_to_secs_relative(epoch)?;
        entries.insert(
            entry.entry_id,
            BulkTimelinesResponseEntry::Ok {
                message: String::new(),
                config,
                data: timeline_to_ui(model, built, epoch)?,
            },
        );
    }
    for entry in per_state_entries {
        let [builder] = entry.builders;
        let built = builder.build();
        let config = built.config.try_to_secs_relative(epoch)?;
        entries.insert(
            entry.entry_id,
            BulkTimelinesResponseEntry::Ok {
                message: String::new(),
                config,
                data: timeline_to_ui_keyed(model, built, epoch)?,
            },
        );
    }

    Ok(BulkTimelinesResponse { entries })
}

pub(super) fn bulk_chunked(
    model: &SimulatorModel,
    request: BulkChunkedTimelineRequest<QueryFilter, OperatorFilter>,
) -> AnalyzerResult<BulkChunkedTimelinesResponse> {
    let view = model.query_view(request.app_params.query_id.into())?;
    let epoch = view.query.earliest_timestamp();
    let visible = view.visible_resource_tree_ids();

    let mut plain_entries = Vec::new();
    let mut per_state_entries = Vec::new();

    for (entry_id, entry) in request.entries {
        let BulkEntryPrep {
            capacities,
            resource_id_filter,
            entity_filter,
            operator_ids,
            long_entities_threshold,
        } = try_prepare_bulk_entry(model, entry, &visible)?;
        let configs = request
            .configs
            .iter()
            .map(|config| config.try_into_binned_span(epoch));
        if entity_filter.entity_type_name.is_some() {
            let mut builders = Vec::with_capacity(request.configs.len());
            for config in configs {
                builders.push(ResourceTimelineByKeyBuilder::try_new(
                    capacities,
                    config?,
                    long_entities_threshold,
                )?);
            }
            per_state_entries.push(BulkEntry {
                entry_id,
                builders,
                resource_id_filter,
                operator_ids,
            });
        } else {
            let mut builders = Vec::with_capacity(request.configs.len());
            for config in configs {
                builders.push(ResourceTimelineBuilder::try_new(
                    capacities,
                    config?,
                    long_entities_threshold,
                )?);
            }
            plain_entries.push(BulkEntry {
                entry_id,
                builders,
                resource_id_filter,
                operator_ids,
            });
        }
    }

    populate_bulk_entries(&mut plain_entries, &mut per_state_entries, model.tasks()?)?;

    let mut entries = StdHashMap::with_capacity(plain_entries.len() + per_state_entries.len());
    for entry in plain_entries {
        let mut timelines = Vec::with_capacity(entry.builders.len());
        for builder in entry.builders {
            let built = builder.build();
            timelines.push(BulkTimelinesResponseEntry::Ok {
                message: String::new(),
                config: built.config.try_to_secs_relative(epoch)?,
                data: timeline_to_ui(model, built, epoch)?,
            });
        }
        entries.insert(entry.entry_id, timelines);
    }
    for entry in per_state_entries {
        let mut timelines = Vec::with_capacity(entry.builders.len());
        for builder in entry.builders {
            let built = builder.build();
            timelines.push(BulkTimelinesResponseEntry::Ok {
                message: String::new(),
                config: built.config.try_to_secs_relative(epoch)?,
                data: timeline_to_ui_keyed(model, built, epoch)?,
            });
        }
        entries.insert(entry.entry_id, timelines);
    }

    Ok(BulkChunkedTimelinesResponse { entries })
}

/// Resolves the selected resources and validates the entity type filter.
fn try_prepare_bulk_entry(
    model: &SimulatorModel,
    request: TimelineRequest<OperatorFilter>,
    visible: &HashSet<Uuid>,
) -> AnalyzerResult<BulkEntryPrep> {
    let entry = match request {
        TimelineRequest::Resource(r) => BulkEntryPrep {
            capacities: model.resource_capacities_of(r.resource_id)?,
            resource_id_filter: [r.resource_id].into_iter().collect(),
            entity_filter: r.entity_filter,
            operator_ids: r.application.operator_ids.into_iter().collect(),
            long_entities_threshold: r.long_entities_threshold_s.map(to_nanosecs),
        },
        TimelineRequest::ResourceGroup(rg) => {
            let capacities = model.resource_capacities(&rg.resource_type_name)?;
            let resource_ids = model.resource_ids_of_type(
                rg.resource_group_id,
                &rg.resource_type_name,
                Some(visible),
            )?;
            BulkEntryPrep {
                capacities,
                resource_id_filter: resource_ids,
                entity_filter: rg.entity_filter,
                operator_ids: rg.app_params.operator_ids.into_iter().collect(),
                long_entities_threshold: rg.long_entities_threshold_s.map(to_nanosecs),
            }
        }
    };
    if let Some(name) = &entry.entity_filter.entity_type_name
        && name != Task::TYPE_NAME
    {
        return Err(SimulatorError::InvalidArgument(format!(
            "{name} is not a known entity type in this model"
        ))
        .into());
    }
    Ok(entry)
}

fn populate_bulk_entries<'a, 'task, Plain, PerState>(
    plain_entries: &mut [BulkEntry<Plain>],
    per_state_entries: &mut [BulkEntry<PerState>],
    tasks: impl Iterator<Item = Task<'task>>,
) -> AnalyzerResult<()>
where
    Plain: AsMut<[ResourceTimelineBuilder<'a>]>,
    PerState: AsMut<[ResourceTimelineByKeyBuilder<'a, &'a str>]>,
{
    let plain_index = index_entries_by_resource(plain_entries);
    let per_state_index = index_entries_by_resource(per_state_entries);

    for task in tasks {
        let task_id = task.id().uuid();
        let operator_id = task.operator_id();
        for (state_name, span, claim) in task.usages() {
            let capacities = || claim.capacities.iter().copied();
            try_for_each_matching_builder(
                plain_entries,
                &plain_index,
                claim.resource_id,
                operator_id,
                |builder| builder.try_push(task_id, span, capacities()),
            )?;
            try_for_each_matching_builder(
                per_state_entries,
                &per_state_index,
                claim.resource_id,
                operator_id,
                |builder| builder.try_push(state_name, task_id, span, capacities()),
            )?;
        }
    }
    Ok(())
}

/// Returns the task histories for the UI, skipping missing tasks.
fn task_entities_to_ui_fsm(
    model: &SimulatorModel,
    entity_ids: &[Uuid],
    epoch: TimeUnixNanoSec,
) -> AnalyzerResult<Vec<FiniteStateMachine>> {
    let mut fsms = Vec::new();
    for &id in entity_ids {
        if let Some(task) = model.task(id.into())? {
            fsms.push(task.try_to_ui_fsm(epoch)?);
        }
    }
    Ok(fsms)
}

/// Returns total resource usage with times relative to the query start.
fn timeline_to_ui(
    model: &SimulatorModel,
    result: ResourceTimeline,
    epoch: TimeUnixNanoSec,
) -> AnalyzerResult<UiResourceTimeline> {
    let config = result.config.try_to_secs_relative(epoch)?;
    let capacities_values = result
        .data
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
    let long_fsms = task_entities_to_ui_fsm(model, &result.long_entities, epoch)?;
    Ok(UiResourceTimeline::Binned(ResourceTimelineBinned {
        config,
        capacities_values,
        long_fsms,
    }))
}

/// Returns resource usage by task state with times relative to the query start.
fn timeline_to_ui_keyed(
    model: &SimulatorModel,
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
    let long_fsms = task_entities_to_ui_fsm(model, &result.long_entities, epoch)?;
    Ok(UiResourceTimeline::BinnedByState(
        ResourceTimelineBinnedByState {
            config,
            capacities_states_values,
            long_fsms,
        },
    ))
}

struct BulkEntryPrep {
    capacities: &'static [CapacityDecl],
    resource_id_filter: HashSet<Uuid>,
    entity_filter: EntityFilter,
    operator_ids: HashSet<Uuid>,
    long_entities_threshold: Option<TimeNanoSec>,
}

/// Returns the indices of the requests that include each resource.
fn index_entries_by_resource<B>(entries: &[BulkEntry<B>]) -> HashMap<Uuid, Vec<usize>> {
    let mut index = HashMap::<Uuid, Vec<usize>>::default();
    for (entry_idx, entry) in entries.iter().enumerate() {
        for &resource_id in &entry.resource_id_filter {
            index.entry(resource_id).or_default().push(entry_idx);
        }
    }
    index
}

fn try_for_each_matching_builder<B>(
    entries: &mut [BulkEntry<impl AsMut<[B]>>],
    index: &HashMap<Uuid, Vec<usize>>,
    resource_id: Uuid,
    operator_id: Option<Uuid>,
    mut push: impl FnMut(&mut B) -> Result<(), UnknownCapacity>,
) -> AnalyzerResult<()> {
    for &idx in index.get(&resource_id).into_iter().flatten() {
        let entry = &mut entries[idx];
        if !operator_matches(&entry.operator_ids, operator_id) {
            continue;
        }
        entry
            .builders
            .as_mut()
            .iter_mut()
            .try_for_each(&mut push)
            .map_err(AnalyzerError::from_source)?;
    }
    Ok(())
}
