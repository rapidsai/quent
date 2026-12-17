// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema::worker::WorkerEvents;

use super::*;

pub type Worker<'a> = &'a NativeEntity<schema::Worker>;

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
