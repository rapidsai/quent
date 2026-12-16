// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema::worker::WorkerEvents;

use super::*;

pub type Worker<'a> = QueryEngineEntity<&'a NativeEntity<schema::Worker>>;

impl<H: WorkerEvents> WorkerEntity for QueryEngineEntity<H> {
    fn to_ui(&self, _epoch: TimeUnixNanoSec) -> query_engine_ui::Worker {
        let init = self.init();
        query_engine_ui::Worker {
            id: self.id().uuid(),
            parent_engine_id: init.as_ref().map(|event| event.parent_engine_id().target),
            instance_name: init.map(|event| event.instance_name().clone()),
            start_unix_ns: Some(self.earliest_timestamp()),
            end_unix_ns: self.exit().is_some().then(|| self.latest_timestamp()),
        }
    }
}
