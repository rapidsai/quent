// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::collections::HashMap as StdHashMap;

use quent_analyzer::{EntityHandle, entity::Id};
use quent_query_engine_analyzer::{AnalyzerResult, OperatorEntity, QueryEngineModel};
use quent_query_engine_ui::{DataFlowTimelineBinned, QueryFilter};
use quent_resource::analysis::categorical::{CategoricalKey, CategoricalTimelineBuilder};
use quent_ui::{
    quantity::CapacityKind,
    timeline::categorical::{
        CategoricalDecl, CategoricalSeries, CategoricalTimelineRequest, DimensionKeyDecl,
        MeasureDecl,
    },
};
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use uuid::Uuid;

use crate::{
    Task, error::SimulatorError, model::SimulatorModel, quantity, schema::SimulatorEntityId,
};

pub(super) fn build(
    model: &SimulatorModel,
    request: CategoricalTimelineRequest<QueryFilter>,
) -> AnalyzerResult<DataFlowTimelineBinned> {
    const MEASURE_TASKS: &str = "tasks";
    const MEASURE_BYTES: &str = "bytes";
    const DIMENSION_NONE: &str = "none";

    let query_id = request.app_params.query_id.into();
    let epoch = model.query_epoch(query_id)?;
    let config = request.config.try_into_binned_span(epoch)?;

    // An empty list requests all measures. Reject unknown names so callers
    // notice typos even when the other names are valid.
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

    let query_view = model.query_view(query_id)?;
    let operator_series: HashMap<_, _> = query_view
        .operators()
        .map(|operator| {
            let id = operator.id();
            let parent_operator_ids = operator.parent_operator_ids();
            let mut series = Vec::with_capacity(1 + parent_operator_ids.len());
            series.push(id);
            series.extend(parent_operator_ids);
            series.sort_unstable_by_key(Id::uuid);
            series.dedup();
            (id, series)
        })
        .collect();

    // Group task states by the name of the host or GPU memory they use.
    let memory_names: HashMap<Uuid, String> = model
        .resources()
        .filter(|resource| {
            matches!(
                resource,
                SimulatorEntityId::HostMemory(_) | SimulatorEntityId::GpuMemory(_)
            )
        })
        .filter_map(|resource| {
            model
                .resource_instance_name(resource)
                .map(|name| (resource.uuid(), name.to_owned()))
        })
        .collect();

    // A memory resource could itself be named "none". States that use no
    // memory need a separate label.
    let mut none_key = DIMENSION_NONE.to_owned();
    while memory_names.values().any(|name| name == &none_key) {
        none_key.push('_');
    }

    // Show only the locations used by this query for the requested measures.
    let mut present_dimensions: HashSet<&str> = HashSet::default();

    let mut builder = CategoricalTimelineBuilder::new(config);
    for task in model.query_tasks(query_id)? {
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

    let mut operators: StdHashMap<Uuid, CategoricalSeries> = StdHashMap::new();
    for (key, bins) in builder.build().data {
        // The UI treats a missing series as zero in every bin.
        if bins.iter().all(|v| *v == 0.0) {
            continue;
        }
        operators
            .entry(key.series.uuid())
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
            quantity: quantity::BYTES.to_owned(),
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
