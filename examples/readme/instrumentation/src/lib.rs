// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::path::PathBuf;

use quent_instrumentation::{ExporterOptions, FileSystemExporterOptions, FileSystemFormat, Uuid};

#[allow(unused)]
pub mod instrumentation {
    include!(concat!(env!("OUT_DIR"), "/readme.rs"));
}

use instrumentation::{Context, Readme, Task, TaskFsm};

/// Exports example events as NDJSON and returns the context ID.
pub fn record(root: impl Into<PathBuf>) -> Result<Uuid, Box<dyn std::error::Error>> {
    let context = Context::<Readme>::try_new(ExporterOptions::FileSystem(
        FileSystemExporterOptions::new(FileSystemFormat::Ndjson, root.into()),
    ))?;
    let mut task = context.observer::<Task>().handle();
    task.running()?;
    task.paused("no input")?;
    task.running()?;
    task.finished()?;

    let task = context.observer::<TaskFsm>().handle();
    let running = task.running(); // FsmHandle<TaskFsm, task_fsm_state::Running>
    let paused = running.paused("no input"); // FsmHandle<TaskFsm, task_fsm_state::Paused>
    let running = paused.running();
    let _finished = running.finished(); // FsmHandle<TaskFsm, task_fsm_state::Finished>
    Ok(context.id())
}
