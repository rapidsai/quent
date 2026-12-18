// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Analyzes a worker cluster trace exported by the Full example.

use std::{env, path::Path};

use quent_analyzer::{
    Timestamp,
    context::ContextSet,
    entity::EntityHandle,
    event::filesystem,
    fsm::{FsmHandle, TransitionHandle},
    resource::{ResourceClaim, ResourceClaims, ResourceMarker},
};

use app::{
    App, AppEntityId, AppStore, Cluster, MemoryPool, Queue, QueueDepth, StageEdge, Task, Thread,
    Worker, WorkerLog, cluster::ClusterEvents, queue_depth::QueueDepthEvents, stage::StageEvents,
    stage_edge::StageEdgeEvents, walk_tree, worker::WorkerEvents, worker_log::WorkerLogEvents,
};

#[allow(unused_imports, dead_code)]
mod app {
    include!(concat!(env!("OUT_DIR"), "/app.rs"));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [directory, id] = args.as_slice() else {
        return Err("Usage: quent-full-analysis EVENTS_DIRECTORY CONTEXT_UUID".into());
    };
    let context_id = id.to_str().ok_or("Expected a context UUID")?.parse()?;
    let loader =
        filesystem::Loader::<App>::try_new(Path::new(directory), ContextSet::one(context_id))?;
    let store = AppStore::try_from_loader(&loader)?;

    if store.num_events::<Cluster>() == 0 {
        return Err("No Cluster events found.".into());
    }

    // Follow scope references from each cluster through its workers and their entities.
    let tree = store.build_ref_tree_index()?;
    for cluster in store.entities::<Cluster>()? {
        println!("Cluster {}", cluster.declaration().instance_name());
        walk_tree(&tree, AppEntityId::Cluster(cluster.id()), |id, depth| {
            println!(
                "{:indent$}{} {}",
                "",
                id.type_name(),
                id.uuid(),
                indent = depth * 2
            );
            true
        })?;
    }

    for worker in store.entities::<Worker>()? {
        if let Some(declaration) = worker.declaration()
            && let Some(cluster) = store.entity(declaration.cluster())?
        {
            println!(
                "Worker {} belongs to {}",
                declaration.instance_name(),
                cluster.declaration().instance_name()
            );
        }
        if let Some(identity) = worker.os_identified() {
            println!(
                "OS process {} thread {}",
                identity.process().native_id,
                identity.thread().native_id
            );
        }
    }

    for log in store.entities::<WorkerLog>()? {
        for event in log.info() {
            println!("INFO [{}] {}", event.timestamp(), event.message());
        }
        for event in log.warning() {
            println!("WARNING [{}] {}", event.timestamp(), event.message());
        }
    }

    for queue_depth in store.entities::<QueueDepth>()? {
        for sample in queue_depth.observed() {
            println!("Queue depth [{}] {}", sample.timestamp(), sample.value());
        }
    }

    for edge in store.entities::<StageEdge>()? {
        let edge = edge.connected();
        if let (Some(source), Some(target)) =
            (store.entity(edge.source())?, store.entity(edge.target())?)
        {
            println!(
                "Pipeline dependency: {} -> {}",
                source.declared().name(),
                target.declared().name()
            );
        }
    }

    for task in store.entities::<Task>()? {
        println!("Task {}", task.id().uuid());
        for state in task.states() {
            println!("  {}: {} ns", state.name(), state.span().duration());
            let transition = state.opening_transition();
            print_claims::<Queue>(transition, "queue");
            print_claims::<Thread>(transition, "thread");
            print_claims::<MemoryPool>(transition, "memory pool");
        }
        if let Some(transition) = task.transitions().last().filter(TransitionHandle::is_final) {
            println!(
                "  {}: final transition at {}",
                transition.name(),
                transition.timestamp()
            );
        }
    }

    Ok(())
}

fn print_claims<R: ResourceMarker>(transition: &impl ResourceClaims<R>, resource: &str) {
    for claim in transition.claims() {
        for value in claim.values() {
            println!(
                "    {resource} {}: {} {}",
                claim.resource_id().uuid(),
                value.value,
                value.capacity
            );
        }
    }
}
