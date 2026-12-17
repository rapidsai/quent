// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema::query::QueryEvents;

use super::*;

pub type Query<'a> = &'a NativeEntity<schema::Query>;

/// Returns the query summary with phase times relative to the query start.
pub(crate) fn query_to_ui(query: impl QueryEvents) -> AnalyzerResult<query_engine_ui::Query> {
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
