// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_analyzer::{
    context::ContextSet, entity::EntityHandle, event::filesystem, fsm::FsmHandle,
};

#[allow(unused_imports, dead_code)]
mod store {
    include!(concat!(env!("OUT_DIR"), "/readme.rs"));
}

use store::{Readme, ReadmeStore, Task, TaskFsm, task::TaskEvents};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = tempfile::tempdir()?;
    let context_id = quent_readme_instrumentation::record(output.path())?;
    let loader = filesystem::Loader::<Readme>::try_new(output.path(), ContextSet::one(context_id))?;
    let store = ReadmeStore::try_from_loader(&loader)?;

    for task in store.entities::<Task>()? {
        println!("Task: {}", task.id().uuid());
        println!("Times run: {}", task.running().count());
        for pause in task.paused() {
            println!("Paused: {}", pause.reason());
        }
        if let Some(finished) = task.finished() {
            let timestamp = finished.timestamp();
            println!("Finished at {timestamp}");
        } else {
            println!("Never finished");
        }
    }

    for task in store.entities::<TaskFsm>()? {
        for state in task.states() {
            println!("{}: {} ns", state.name(), state.span().duration());
        }
    }
    Ok(())
}
