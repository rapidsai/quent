// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema::query::QueryEvents;

use super::*;

pub type Query<'a> = QueryEngineEntity<&'a NativeEntity<schema::Query>>;

impl<H: QueryEvents> QueryEntity for QueryEngineEntity<H> {
    fn to_ui(&self) -> AnalyzerResult<query_engine_ui::Query> {
        let init = self.init();
        let epoch = self.earliest_timestamp();
        let relative = |timestamp| try_to_secs_relative(timestamp, epoch);
        Ok(query_engine_ui::Query {
            id: self.id().uuid(),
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
            planning_s: self
                .planning()
                .map(|event| relative(event.timestamp()))
                .transpose()?,
            executing_s: self
                .executing()
                .map(|event| relative(event.timestamp()))
                .transpose()?,
            completed_s: self
                .done()
                .map(|event| relative(event.timestamp()))
                .transpose()?,
        })
    }
}
