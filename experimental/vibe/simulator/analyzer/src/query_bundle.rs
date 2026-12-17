// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::collections::HashMap;

use quent_analyzer::EntityHandle;
use quent_events::EventModel;
use quent_query_engine_analyzer::{
    AnalyzerError, AnalyzerResult, EngineEntity, OperatorEntity, PlanEntity, PortEntity,
    QueryEntity, WorkerEntity,
};
use quent_query_engine_ui::{QueryBundle, QueryEntities};
use quent_time::to_secs;
use quent_ui::resource::{Resource, ResourceGroup, ResourceTypePresentation};
use rustc_hash::FxHashSet as HashSet;
use tracing::debug;
use uuid::Uuid;

use crate::{Task, entity_span, model::SimulatorModel, quantity, schema::Simulator};

pub(super) fn build(model: &SimulatorModel, query_id: Uuid) -> AnalyzerResult<QueryBundle> {
    debug!("building a view of the selected query");
    // TODO(johanpel): Consider caching the query view for repeated requests.
    let view = model.query_view(query_id.into())?;
    let epoch = view.query.earliest_timestamp();
    let duration_s = to_secs(entity_span(&view.query)?.duration());

    debug!("converting query engine entities to their corresponding UI types");
    let engine = view.engine.to_ui()?;
    let query = view.query.to_ui()?;
    let workers = view
        .workers()
        .map(|worker| (worker.id().uuid(), worker.to_ui(epoch)))
        .collect();
    let plans = view
        .plans()
        .map(|plan| (plan.id().uuid(), plan.to_ui()))
        .collect();
    let operators = view
        .operators()
        .map(|operator| (operator.id().uuid(), operator.to_ui(epoch)))
        .collect::<HashMap<_, _>>();
    let ports = view
        .ports()
        .map(|port| (port.id().uuid(), port.to_ui(epoch)))
        .collect();
    let unique_operator_names = operators
        .values()
        .filter_map(|operator| operator.operator_type_name.as_deref())
        .collect::<HashSet<_>>()
        .into_iter()
        .map(str::to_owned)
        .collect();

    debug!("converting simulator entities to type-erased resources and resource groups for the UI");
    // For example, host memory and GPU memory both become `Resource` records.
    // The UI can tell them apart by `type_name`.
    let resources = model
        .resources()
        .map(|resource| {
            let id = resource.uuid();
            let parent_group_id = model.parent_id(resource).ok_or_else(|| {
                AnalyzerError::Validation(format!("resource {id} is the Reference Tree root"))
            })?;
            Ok((
                id,
                Resource {
                    id,
                    type_name: resource.type_name().to_owned(),
                    instance_name: model
                        .resource_instance_name(resource)
                        .unwrap_or_default()
                        .to_owned(),
                    parent_group_id,
                },
            ))
        })
        .collect::<AnalyzerResult<_>>()?;
    let resource_types = model
        .resource_types
        .iter()
        .map(|(&name, capacities)| {
            let presentation = ResourceTypePresentation {
                schema_path: name.to_owned(),
                // The simulator uses capacity names as UI quantity keys.
                capacity_quantities: capacities
                    .iter()
                    .map(|capacity| (capacity.name.to_owned(), capacity.name.to_owned()))
                    .collect(),
                display_order: model.fsm_display_order([name]),
            };
            (name.to_owned(), presentation)
        })
        .collect();
    let resource_groups = model
        .resource_groups()
        .map(|group| {
            let id = group.uuid();
            (
                id,
                ResourceGroup {
                    id,
                    type_name: group.type_name().to_owned(),
                    instance_name: model
                        .resource_scope_instance_name(group)
                        .unwrap_or_default()
                        .to_owned(),
                    parent_group_id: model.parent_id(group),
                },
            )
        })
        .collect();
    let resource_group_types = model
        .resource_group_types
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    let recorded_fsm_paths = view
        .has_tasks()
        .then(|| Task::TYPE_NAME.to_owned())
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

    debug!("building the UI resource tree for the selected query");
    let resource_tree = model.resource_tree_ui(&view.visible_resource_tree_ids())?;

    Ok(QueryBundle {
        query_id,
        entities,
        plan_tree: view.plan_tree.to_ui(),
        resource_tree,
        unique_operator_names,
        quantity_specs: quantity::specs(),
        start_time_unix_ns: epoch,
        duration_s,
        schema: Simulator::schema(),
    })
}
