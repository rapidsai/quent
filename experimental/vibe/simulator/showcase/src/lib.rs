// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Deterministic, presentation-scale query-engine telemetry.
//!
//! The scenario uses explicit IDs and logical timestamps. It keeps the demo
//! visually rich without inheriting runtime scheduling or random-number entropy.

use quent_dynamic_attributes::DynamicAttribute;
use quent_simulator_instrumentation as instr;
use uuid::Uuid;

type SimulatorContext = instr::Context<instr::Simulator>;

pub const CONTEXT_ID: Uuid = Uuid::from_u128(0x01a07b4c86ab797197c1000000000001);
pub const ENGINE_ID: Uuid = Uuid::from_u128(0x01a07b4c86ab797197c124879c41910e);
pub const QUERY_ID: Uuid = Uuid::from_u128(0x01a07b4c86ab797197c128ffb10dde0d);

const ID_NAMESPACE: u128 = 0x51f7ca5e000070008000000000000000;
const LOGICAL_PLAN_ID: Uuid = Uuid::from_u128(ID_NAMESPACE | (20_u128 << 48));
const NETWORK_ID: Uuid = Uuid::from_u128(ID_NAMESPACE | (10_u128 << 48));

const WORKER_COUNT: usize = 4;
const THREADS_PER_WORKER: usize = 4;
const TASKS_PER_OPERATOR: usize = 4;
const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * 1024 * 1024;

// Paired inputs arrive in bursts; blocking operators introduce visible phase gaps.
const OPERATOR_START_MS: [u64; 11] = [
    2_000, 3_450, 2_220, 3_620, 5_150, 7_100, 8_650, 10_150, 11_400, 13_750, 14_650,
];
const OPERATOR_DURATION_MS: [u64; 11] = [
    1_180, 920, 1_300, 820, 1_550, 1_320, 1_180, 760, 1_650, 620, 1_280,
];
const OPERATOR_INPUT_MIB: [u64; 11] = [192, 576, 128, 384, 960, 1_536, 420, 240, 280, 48, 24];
const TASK_START_OFFSET_MS: [u64; TASKS_PER_OPERATOR] = [0, 70, 410, 485];
const TASK_DURATION_DELTA_MS: [u64; TASKS_PER_OPERATOR] = [20, 140, 310, 70];
const TASK_SIZE_PERCENT: [u64; TASKS_PER_OPERATOR] = [70, 145, 95, 180];
const WORKER_START_OFFSET_MS: [u64; WORKER_COUNT] = [0, 45, 125, 190];
const WORKER_DURATION_DELTA_MS: [u64; WORKER_COUNT] = [0, 90, 35, 160];
const WORKER_SIZE_PERCENT: [u64; WORKER_COUNT] = [90, 125, 80, 110];

const LOGICAL_TYPES: [&str; 25] = [
    "Scan",
    "Project",
    "Scan",
    "Project",
    "Join",
    "Aggregate",
    "Scan",
    "Project",
    "Scan",
    "Project",
    "Join",
    "Aggregate",
    "Join",
    "Aggregate",
    "Filter",
    "Udf",
    "Scan",
    "Project",
    "Join",
    "Filter",
    "Udf",
    "Aggregate",
    "Sort",
    "Limit",
    "Output",
];

const PHYSICAL_TYPES: [&str; 11] = [
    "FileSystemScan",
    "GpuDecode",
    "FileSystemScan",
    "GpuDecode",
    "JoinPartition",
    "JoinLocal",
    "Aggregate",
    "Filter",
    "Sort",
    "Limit",
    "Output",
];

const PHYSICAL_EDGES: [(usize, usize, &str, &str); 10] = [
    (0, 1, "out", "in"),
    (2, 3, "out", "in"),
    (1, 4, "out", "left"),
    (3, 4, "out", "right"),
    (4, 5, "out", "partitioned_in"),
    (5, 6, "out", "in"),
    (6, 7, "out", "in"),
    (7, 8, "out", "in"),
    (8, 9, "out", "in"),
    (9, 10, "out", "in"),
];

macro_rules! ts {
    ($timestamp:expr, $expression:expr) => {{
        ::quent_time::set_timestamp($timestamp);
        $expression
    }};
}

fn id(group: u16, index: usize) -> Uuid {
    Uuid::from_u128(ID_NAMESPACE | ((group as u128) << 48) | index as u128)
}

fn entity_ref<E>(id: Uuid) -> instr::EntityRef<E> {
    instr::EntityRef::new(id, ())
}

#[derive(Clone, Copy)]
struct WorkerResources {
    worker: Uuid,
    host_memory: Uuid,
    storage: Uuid,
    storage_to_host: Uuid,
    executor: Uuid,
    threads: [Uuid; THREADS_PER_WORKER],
    gpu: Uuid,
    gpu_memory: Uuid,
    host_to_gpu: Uuid,
    network_channel: Uuid,
}

struct OperatorSpec {
    id: Uuid,
    instance_name: String,
    type_name: &'static str,
    parents: Vec<Uuid>,
}

#[derive(Clone, Copy)]
struct EdgeSpec {
    source_operator: Uuid,
    target_operator: Uuid,
    source_port: Uuid,
    target_port: Uuid,
    source_name: &'static str,
    target_name: &'static str,
}

struct PlanSpec {
    id: Uuid,
    operators: Vec<OperatorSpec>,
    edges: Vec<EdgeSpec>,
}

#[derive(Clone, Copy)]
struct TaskProfile {
    start: u64,
    end: u64,
    bytes: u64,
}

fn task_profile(worker_index: usize, operator_index: usize, task_index: usize) -> TaskProfile {
    let start_ms = OPERATOR_START_MS[operator_index]
        + WORKER_START_OFFSET_MS[worker_index]
        + TASK_START_OFFSET_MS[task_index];
    let straggler_ms = u64::from(
        (worker_index == 0 || worker_index == WORKER_COUNT - 1)
            && operator_index == 5
            && task_index == TASKS_PER_OPERATOR - 1,
    ) * 650;
    let duration_ms = OPERATOR_DURATION_MS[operator_index]
        + WORKER_DURATION_DELTA_MS[worker_index]
        + TASK_DURATION_DELTA_MS[task_index]
        + straggler_ms;
    let bytes = OPERATOR_INPUT_MIB[operator_index]
        * MIB
        * TASK_SIZE_PERCENT[task_index]
        * WORKER_SIZE_PERCENT[worker_index]
        / 10_000;

    TaskProfile {
        start: start_ms * 1_000_000,
        end: (start_ms + duration_ms) * 1_000_000,
        bytes,
    }
}

/// Emit the deterministic showcase into `context`.
pub fn emit(context: &SimulatorContext) {
    let mut engine = context
        .observer::<instr::Engine>()
        .handle_with_id(ENGINE_ID);
    ts!(
        0,
        engine
            .init(
                instr::EngineImplementationAttributes {
                    name: Some("Quent Showcase".into()),
                    version: Some("1".into()),
                    custom_attributes: vec![DynamicAttribute::string(
                        "scenario",
                        "deterministic-showcase-v2",
                    )]
                    .into(),
                },
                Some("holodeck-910e".into()),
                instr::EngineConfiguration {
                    workers: WORKER_COUNT as u64,
                    threads_per_worker: THREADS_PER_WORKER as u64,
                    gpus_per_worker: 1,
                    num_workloads: 1,
                    num_queries: 1,
                },
            )
            .unwrap()
    );

    let workers = declare_resources(context);
    let query = context.observer::<instr::Query>().handle_with_id(QUERY_ID);
    let query = ts!(
        1_000_000_000,
        query.init("Q42", entity_ref(ENGINE_ID), "Showcase workload", 0,)
    );
    let query = ts!(1_100_000_000, query.planning());

    let logical = declare_logical_plan(context);
    let physical = workers
        .iter()
        .enumerate()
        .map(|(worker_index, worker)| declare_physical_plan(context, worker_index, worker.worker))
        .collect::<Vec<_>>();

    let query = ts!(2_000_000_000, query.executing());
    for (worker_index, worker) in workers.iter().enumerate() {
        emit_worker_tasks(context, worker_index, worker, &physical[worker_index]);
    }
    emit_statistics(context, &logical, &physical);

    ts!(18_300_000_000, drop(query.done()));
    for worker in workers.iter().rev() {
        ts!(
            18_500_000_000,
            context
                .observer::<instr::Worker>()
                .handle_with_id(worker.worker)
                .exit()
                .unwrap()
        );
    }
    ts!(18_600_000_000, engine.exit().unwrap());
}

fn declare_resources(context: &SimulatorContext) -> [WorkerResources; WORKER_COUNT] {
    ts!(
        100_000_000,
        context
            .observer::<instr::Network>()
            .handle_with_id(NETWORK_ID)
            .declaration("Network", entity_ref(ENGINE_ID))
            .unwrap()
    );

    std::array::from_fn(|worker_index| {
        let resources = WorkerResources {
            worker: id(1, worker_index),
            host_memory: id(2, worker_index),
            storage: id(3, worker_index),
            storage_to_host: id(4, worker_index),
            executor: id(5, worker_index),
            threads: std::array::from_fn(|thread| id(6, worker_index * 10 + thread)),
            gpu: id(7, worker_index),
            gpu_memory: id(8, worker_index),
            host_to_gpu: id(9, worker_index),
            network_channel: id(11, worker_index),
        };
        let timestamp = 200_000_000 + worker_index as u64 * 10_000_000;

        ts!(
            timestamp,
            context
                .observer::<instr::Worker>()
                .handle_with_id(resources.worker)
                .init(entity_ref(ENGINE_ID), format!("worker-{worker_index}"))
                .unwrap()
        );
        ts!(
            timestamp,
            context
                .observer::<instr::HostMemory>()
                .handle_with_id(resources.host_memory)
                .declaration("Host memory", entity_ref(resources.worker))
                .unwrap()
        );
        ts!(
            timestamp,
            context
                .observer::<instr::Storage>()
                .handle_with_id(resources.storage)
                .declaration("Storage", entity_ref(resources.worker))
                .unwrap()
        );
        ts!(
            timestamp,
            context
                .observer::<instr::StorageChannel>()
                .handle_with_id(resources.storage_to_host)
                .declaration("NVMe → host", entity_ref(resources.worker))
                .unwrap()
        );
        ts!(
            timestamp,
            context
                .observer::<instr::TaskExecutor>()
                .handle_with_id(resources.executor)
                .declaration("GPU task executor", entity_ref(resources.worker))
                .unwrap()
        );
        for (thread_index, thread) in resources.threads.iter().enumerate() {
            ts!(
                timestamp,
                context
                    .observer::<instr::TaskExecutorThread>()
                    .handle_with_id(*thread)
                    .declaration(
                        format!("thread-{thread_index}"),
                        entity_ref(resources.executor),
                    )
                    .unwrap()
            );
        }
        ts!(
            timestamp,
            context
                .observer::<instr::Gpu>()
                .handle_with_id(resources.gpu)
                .declaration("GPU 0", entity_ref(resources.worker))
                .unwrap()
        );
        ts!(
            timestamp,
            context
                .observer::<instr::GpuMemory>()
                .handle_with_id(resources.gpu_memory)
                .declaration("GPU 0 memory", entity_ref(resources.gpu))
                .unwrap()
        );
        ts!(
            timestamp,
            context
                .observer::<instr::PcieChannel>()
                .handle_with_id(resources.host_to_gpu)
                .declaration("Host → GPU 0", entity_ref(resources.gpu))
                .unwrap()
        );
        ts!(
            timestamp,
            context
                .observer::<instr::NetworkChannel>()
                .handle_with_id(resources.network_channel)
                .declaration(
                    format!("worker-{worker_index} shuffle"),
                    entity_ref(NETWORK_ID),
                )
                .unwrap()
        );
        resources
    })
}

fn logical_operator_id(index: usize) -> Uuid {
    id(21, index)
}

fn declare_logical_plan(context: &SimulatorContext) -> PlanSpec {
    let operators = LOGICAL_TYPES
        .iter()
        .enumerate()
        .map(|(index, type_name)| OperatorSpec {
            id: logical_operator_id(index),
            instance_name: format!("{index}:{type_name}"),
            type_name,
            parents: Vec::new(),
        })
        .collect::<Vec<_>>();
    let pairs = [
        (0, 1, "out", "in"),
        (2, 3, "out", "in"),
        (1, 4, "out", "left"),
        (3, 4, "out", "right"),
        (4, 5, "out", "in"),
        (6, 7, "out", "in"),
        (8, 9, "out", "in"),
        (7, 10, "out", "left"),
        (9, 10, "out", "right"),
        (10, 11, "out", "in"),
        (5, 12, "out", "left"),
        (11, 12, "out", "right"),
        (12, 13, "out", "in"),
        (13, 14, "out", "in"),
        (14, 15, "out", "in"),
        (16, 17, "out", "in"),
        (15, 18, "out", "left"),
        (17, 18, "out", "right"),
        (18, 19, "out", "in"),
        (19, 20, "out", "in"),
        (20, 21, "out", "in"),
        (21, 22, "out", "in"),
        (22, 23, "out", "in"),
        (23, 24, "out", "in"),
    ];
    let edges = pairs
        .into_iter()
        .enumerate()
        .map(
            |(edge_index, (source, target, source_name, target_name))| EdgeSpec {
                source_operator: operators[source].id,
                target_operator: operators[target].id,
                source_port: id(22, edge_index * 2),
                target_port: id(22, edge_index * 2 + 1),
                source_name,
                target_name,
            },
        )
        .collect();
    let plan = PlanSpec {
        id: LOGICAL_PLAN_ID,
        operators,
        edges,
    };
    declare_plan(context, &plan, "logical", None, None, 1_200_000_000);
    plan
}

fn physical_operator_id(worker_index: usize, operator_index: usize) -> Uuid {
    id(31, worker_index * 100 + operator_index)
}

fn declare_physical_plan(
    context: &SimulatorContext,
    worker_index: usize,
    worker_id: Uuid,
) -> PlanSpec {
    let parent_indexes: [&[usize]; 11] = [
        &[0, 1],
        &[1],
        &[2, 3],
        &[3],
        &[4, 10, 12, 18],
        &[4, 10, 12, 18],
        &[21],
        &[19],
        &[22],
        &[23],
        &[24],
    ];
    let operators = PHYSICAL_TYPES
        .iter()
        .enumerate()
        .map(|(index, type_name)| OperatorSpec {
            id: physical_operator_id(worker_index, index),
            instance_name: format!("{index}:{type_name}"),
            type_name,
            parents: parent_indexes[index]
                .iter()
                .map(|logical_index| logical_operator_id(*logical_index))
                .collect(),
        })
        .collect::<Vec<_>>();
    let edges = PHYSICAL_EDGES
        .iter()
        .enumerate()
        .map(
            |(edge_index, &(source, target, source_name, target_name))| EdgeSpec {
                source_operator: operators[source].id,
                target_operator: operators[target].id,
                source_port: id(32, worker_index * 100 + edge_index * 2),
                target_port: id(32, worker_index * 100 + edge_index * 2 + 1),
                source_name,
                target_name,
            },
        )
        .collect();
    let plan = PlanSpec {
        id: id(30, worker_index),
        operators,
        edges,
    };
    declare_plan(
        context,
        &plan,
        &format!("physical (worker-{worker_index})"),
        Some(LOGICAL_PLAN_ID),
        Some(worker_id),
        1_400_000_000,
    );
    plan
}

fn declare_plan(
    context: &SimulatorContext,
    plan: &PlanSpec,
    name: &str,
    parent_plan: Option<Uuid>,
    worker: Option<Uuid>,
    timestamp: u64,
) {
    let edges = plan
        .edges
        .iter()
        .map(|edge| instr::Edge {
            source: entity_ref(edge.source_port),
            target: entity_ref(edge.target_port),
        })
        .collect();
    ts!(
        timestamp,
        context
            .observer::<instr::Plan>()
            .handle_with_id(plan.id)
            .declaration(
                instr::PlanParent {
                    query_id: entity_ref(QUERY_ID),
                    plan_id: parent_plan.map(entity_ref),
                },
                name,
                edges,
                worker.map(entity_ref),
            )
            .unwrap()
    );
    for operator in &plan.operators {
        ts!(
            timestamp,
            context
                .observer::<instr::Operator>()
                .handle_with_id(operator.id)
                .declaration(
                    entity_ref(plan.id),
                    operator.parents.iter().copied().map(entity_ref).collect(),
                    operator.instance_name.clone(),
                    operator.type_name,
                    Default::default(),
                )
                .unwrap()
        );
    }
    for edge in &plan.edges {
        for (port_id, operator_id, port_name) in [
            (edge.source_port, edge.source_operator, edge.source_name),
            (edge.target_port, edge.target_operator, edge.target_name),
        ] {
            ts!(
                timestamp,
                context
                    .observer::<instr::Port>()
                    .handle_with_id(port_id)
                    .declaration(entity_ref(operator_id), port_name)
                    .unwrap()
            );
        }
    }
}

fn emit_worker_tasks(
    context: &SimulatorContext,
    worker_index: usize,
    resources: &WorkerResources,
    plan: &PlanSpec,
) {
    for (operator_index, operator) in plan.operators.iter().enumerate() {
        for task_index in 0..TASKS_PER_OPERATOR {
            let task_id = id(
                40,
                worker_index * 10_000 + operator_index * 100 + task_index,
            );
            let profile = task_profile(worker_index, operator_index, task_index);
            let thread = resources.threads[task_index % THREADS_PER_WORKER];
            let task_name = format!("worker-{worker_index}/{}/{task_index}", operator.type_name);

            match operator_index {
                0 | 2 => emit_scan_task(
                    context,
                    resources,
                    operator.id,
                    task_id,
                    thread,
                    &task_name,
                    profile.start,
                    profile.end,
                    profile.bytes,
                ),
                1 | 3 => emit_decode_task(
                    context,
                    resources,
                    operator.id,
                    task_id,
                    thread,
                    &task_name,
                    profile.start,
                    profile.end,
                    profile.bytes,
                ),
                4 => emit_shuffle_task(
                    context,
                    resources,
                    operator.id,
                    task_id,
                    thread,
                    &task_name,
                    profile.start,
                    profile.end,
                    profile.bytes,
                ),
                10 => emit_output_task(
                    context,
                    resources,
                    operator.id,
                    task_id,
                    thread,
                    &task_name,
                    profile.start,
                    profile.end,
                    profile.bytes,
                ),
                _ => emit_gpu_task(
                    context,
                    resources,
                    operator.id,
                    task_id,
                    thread,
                    &task_name,
                    profile.start,
                    profile.end,
                    profile.bytes,
                ),
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_scan_task(
    context: &SimulatorContext,
    resources: &WorkerResources,
    operator_id: Uuid,
    task_id: Uuid,
    thread: Uuid,
    name: &str,
    start: u64,
    end: u64,
    bytes: u64,
) {
    let task = context.observer::<instr::Task>().handle_with_id(task_id);
    let task = ts!(start, task.queueing(name, entity_ref(operator_id)));
    let task = ts!(
        start + 40_000_000,
        task.allocating(instr::EntityRef::new(
            thread,
            instr::TaskExecutorThreadUsage,
        ))
    );
    let task = ts!(
        start + 100_000_000,
        task.loading(
            instr::EntityRef::new(thread, instr::TaskExecutorThreadUsage),
            Some(instr::EntityRef::new(
                resources.storage_to_host,
                instr::StorageChannelUsage { bytes },
            )),
            None,
            Some(instr::EntityRef::new(
                resources.host_memory,
                instr::HostMemoryUsage { bytes },
            )),
            None,
        )
    );
    let task = ts!(
        start + 280_000_000,
        task.computing(
            "read parquet row groups",
            bytes,
            instr::EntityRef::new(thread, instr::TaskExecutorThreadUsage),
            Some(instr::EntityRef::new(
                resources.host_memory,
                instr::HostMemoryUsage { bytes },
            )),
            None,
        )
    );
    ts!(end, drop(task.exit()));
}

#[allow(clippy::too_many_arguments)]
fn emit_decode_task(
    context: &SimulatorContext,
    resources: &WorkerResources,
    operator_id: Uuid,
    task_id: Uuid,
    thread: Uuid,
    name: &str,
    start: u64,
    end: u64,
    bytes: u64,
) {
    let task = context.observer::<instr::Task>().handle_with_id(task_id);
    let task = ts!(start, task.queueing(name, entity_ref(operator_id)));
    let task = ts!(
        start + 40_000_000,
        task.allocating(instr::EntityRef::new(
            thread,
            instr::TaskExecutorThreadUsage,
        ))
    );
    let task = ts!(
        start + 100_000_000,
        task.loading(
            instr::EntityRef::new(thread, instr::TaskExecutorThreadUsage),
            None,
            Some(instr::EntityRef::new(
                resources.host_to_gpu,
                instr::PcieChannelUsage { bytes },
            )),
            None,
            Some(instr::EntityRef::new(
                resources.gpu_memory,
                instr::GpuMemoryUsage { bytes },
            )),
        )
    );
    let task = ts!(
        start + 230_000_000,
        task.computing(
            "decode columns",
            bytes,
            instr::EntityRef::new(thread, instr::TaskExecutorThreadUsage),
            None,
            Some(instr::EntityRef::new(
                resources.gpu_memory,
                instr::GpuMemoryUsage { bytes: bytes * 2 },
            )),
        )
    );
    ts!(end, drop(task.exit()));
}

#[allow(clippy::too_many_arguments)]
fn emit_gpu_task(
    context: &SimulatorContext,
    resources: &WorkerResources,
    operator_id: Uuid,
    task_id: Uuid,
    thread: Uuid,
    name: &str,
    start: u64,
    end: u64,
    bytes: u64,
) {
    let task = context.observer::<instr::Task>().handle_with_id(task_id);
    let task = ts!(start, task.queueing(name, entity_ref(operator_id)));
    let task = ts!(
        start + 45_000_000,
        task.allocating(instr::EntityRef::new(
            thread,
            instr::TaskExecutorThreadUsage,
        ))
    );
    let task = ts!(
        start + 150_000_000,
        task.computing(
            name,
            bytes,
            instr::EntityRef::new(thread, instr::TaskExecutorThreadUsage),
            Some(instr::EntityRef::new(
                resources.host_memory,
                instr::HostMemoryUsage { bytes: bytes / 8 },
            )),
            Some(instr::EntityRef::new(
                resources.gpu_memory,
                instr::GpuMemoryUsage { bytes },
            )),
        )
    );
    ts!(end, drop(task.exit()));
}

#[allow(clippy::too_many_arguments)]
fn emit_shuffle_task(
    context: &SimulatorContext,
    resources: &WorkerResources,
    operator_id: Uuid,
    task_id: Uuid,
    thread: Uuid,
    name: &str,
    start: u64,
    end: u64,
    bytes: u64,
) {
    let task = context.observer::<instr::Task>().handle_with_id(task_id);
    let task = ts!(start, task.queueing(name, entity_ref(operator_id)));
    let task = ts!(
        start + 45_000_000,
        task.allocating(instr::EntityRef::new(
            thread,
            instr::TaskExecutorThreadUsage,
        ))
    );
    let task = ts!(
        start + 150_000_000,
        task.computing(
            "partition join keys",
            bytes,
            instr::EntityRef::new(thread, instr::TaskExecutorThreadUsage),
            Some(instr::EntityRef::new(
                resources.host_memory,
                instr::HostMemoryUsage { bytes: bytes / 8 },
            )),
            Some(instr::EntityRef::new(
                resources.gpu_memory,
                instr::GpuMemoryUsage { bytes },
            )),
        )
    );
    let task = ts!(
        start + 720_000_000,
        task.sending(
            instr::EntityRef::new(thread, instr::TaskExecutorThreadUsage),
            instr::EntityRef::new(
                resources.network_channel,
                instr::NetworkChannelUsage { bytes: bytes / 2 },
            ),
        )
    );
    ts!(end, drop(task.exit()));
}

#[allow(clippy::too_many_arguments)]
fn emit_output_task(
    context: &SimulatorContext,
    resources: &WorkerResources,
    operator_id: Uuid,
    task_id: Uuid,
    thread: Uuid,
    name: &str,
    start: u64,
    end: u64,
    bytes: u64,
) {
    let task = context.observer::<instr::Task>().handle_with_id(task_id);
    let task = ts!(start, task.queueing(name, entity_ref(operator_id)));
    let task = ts!(
        start + 45_000_000,
        task.allocating(instr::EntityRef::new(
            thread,
            instr::TaskExecutorThreadUsage,
        ))
    );
    let task = ts!(
        start + 150_000_000,
        task.computing(
            "assemble result",
            bytes,
            instr::EntityRef::new(thread, instr::TaskExecutorThreadUsage),
            Some(instr::EntityRef::new(
                resources.host_memory,
                instr::HostMemoryUsage { bytes },
            )),
            None,
        )
    );
    let task = ts!(
        start + 700_000_000,
        task.spilling(
            instr::EntityRef::new(thread, instr::TaskExecutorThreadUsage),
            instr::EntityRef::new(
                resources.storage_to_host,
                instr::StorageChannelUsage { bytes },
            ),
        )
    );
    let task = ts!(
        start + 850_000_000,
        task.allocating(instr::EntityRef::new(
            thread,
            instr::TaskExecutorThreadUsage,
        ))
    );
    let task = ts!(
        start + 900_000_000,
        task.computing(
            "finalize output",
            0,
            instr::EntityRef::new(thread, instr::TaskExecutorThreadUsage),
            Some(instr::EntityRef::new(
                resources.host_memory,
                instr::HostMemoryUsage { bytes: 0 },
            )),
            None,
        )
    );
    ts!(end, drop(task.exit()));
}

fn emit_statistics(context: &SimulatorContext, logical: &PlanSpec, physical: &[PlanSpec]) {
    for operator in logical
        .operators
        .iter()
        .chain(physical.iter().flat_map(|plan| &plan.operators))
    {
        ts!(
            18_000_000_000,
            context
                .observer::<instr::Operator>()
                .handle_with_id(operator.id)
                .statistics(
                    vec![
                        DynamicAttribute::string("type", operator.type_name),
                        DynamicAttribute::u64("tasks_processed", TASKS_PER_OPERATOR as u64),
                        DynamicAttribute::u64("input_bytes", 2 * GIB),
                        DynamicAttribute::u64("output_bytes", GIB),
                    ]
                    .into(),
                )
                .unwrap()
        );
    }
    for edge in logical
        .edges
        .iter()
        .chain(physical.iter().flat_map(|plan| &plan.edges))
    {
        for port in [edge.source_port, edge.target_port] {
            ts!(
                18_000_000_000,
                context
                    .observer::<instr::Port>()
                    .handle_with_id(port)
                    .statistics(
                        vec![
                            DynamicAttribute::u64("bytes", GIB),
                            DynamicAttribute::u64("rows", 4_000_000),
                        ]
                        .into(),
                    )
                    .unwrap()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use quent_analyzer::event::{CombinedEventLoader, filesystem::Loader};
    use quent_events::Event;
    use quent_instrumentation::{ExporterOptions, FileSystemExporterOptions, FileSystemFormat};
    use quent_query_engine_analyzer::ui::UiAnalyzer;
    use quent_query_engine_ui::{OperatorFilter, QueryFilter};
    use quent_simulator_analyzer::{
        SimulatorUiAnalyzer,
        schema::{Simulator, SimulatorEvent},
    };
    use quent_ui::{
        entities::request::{
            EntityListEntry, EntityListFilter, EntityListRequest, EntityScope, EntitySortKey, Sort,
            SortDir, TimeWindow,
        },
        paginate::PageParams,
        timeline::{categorical::CategoricalTimelineRequest, request::TimelineConfig},
    };

    use super::*;

    fn events() -> Vec<Event<SimulatorEvent>> {
        let output = tempfile::tempdir().unwrap();
        let context = SimulatorContext::try_with_id(
            CONTEXT_ID,
            ExporterOptions::FileSystem(FileSystemExporterOptions::new(
                FileSystemFormat::Ndjson,
                output.path().to_path_buf(),
            )),
        )
        .unwrap();
        emit(&context);
        drop(context);
        let mut events = Loader::<Simulator>::try_new(
            output.path(),
            quent_analyzer::context::ContextSet::one(CONTEXT_ID),
        )
        .unwrap()
        .combined_events()
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
        events.sort_by_key(|event| (event.timestamp, event.id));
        events
    }

    fn analyzer() -> SimulatorUiAnalyzer {
        SimulatorUiAnalyzer::try_new(ENGINE_ID, events().into_iter()).unwrap()
    }

    #[test]
    fn emits_identical_event_payloads() {
        assert_eq!(
            postcard::to_allocvec(&events()).unwrap(),
            postcard::to_allocvec(&events()).unwrap()
        );
    }

    #[test]
    fn task_profiles_have_repeatable_bursts_and_skew() {
        let first_scan = task_profile(0, 0, 0);
        let second_scan = task_profile(0, 2, 0);
        let first_burst = task_profile(0, 0, 1);
        let second_burst = task_profile(0, 0, 2);
        let regular_join = task_profile(0, 5, 2);
        let straggling_join = task_profile(0, 5, 3);
        let final_output = task_profile(WORKER_COUNT - 1, 10, TASKS_PER_OPERATOR - 1);

        assert!(second_scan.start < first_scan.end);
        assert!(second_burst.start - first_burst.start > 300_000_000);
        assert!(
            straggling_join.end - straggling_join.start > regular_join.end - regular_join.start
        );
        assert_ne!(first_scan.bytes, first_burst.bytes);
        assert!(final_output.end < 18_300_000_000);
    }

    /// A task using host and GPU memory contributes bytes to both locations but counts once.
    #[test]
    fn data_flow_counts_each_memory_claim() {
        // Only the first JoinLocal task on worker 0 is computing in this window.
        let timeline = analyzer()
            .data_flow_timeline(CategoricalTimelineRequest {
                app_params: QueryFilter { query_id: QUERY_ID },
                measures: Vec::new(),
                config: TimelineConfig {
                    start: 6.25,
                    end: 6.32,
                    num_bins: 1,
                },
            })
            .unwrap();
        let values = &timeline.operators[&physical_operator_id(0, 5)].values;
        let bytes = task_profile(0, 5, 0).bytes;
        let resident = &values["bytes"]["computing"];
        assert_eq!(resident["Host memory"], [(bytes / 8) as f64]);
        assert_eq!(resident["GPU 0 memory"], [bytes as f64]);
        let tasks = &values["tasks"]["computing"];
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks["Host memory"], [1.0]);
    }

    #[test]
    fn satisfies_the_demo_contract() {
        let analyzer = analyzer();
        let bundle = analyzer.query_bundle(QUERY_ID).unwrap();

        assert_eq!(bundle.entities.workers.len(), WORKER_COUNT);
        assert_eq!(bundle.entities.plans.len(), WORKER_COUNT + 1);
        assert!(
            bundle
                .unique_operator_names
                .iter()
                .any(|name| name == "Join")
        );
        assert!(
            bundle
                .unique_operator_names
                .iter()
                .any(|name| name == "Project")
        );
        assert!(bundle.duration_s > 17.0);

        let response = analyzer
            .list_entities(EntityListRequest {
                entry: EntityListEntry {
                    window: TimeWindow {
                        start: 0.0,
                        end: bundle.duration_s,
                    },
                    filter: EntityListFilter {
                        scope: Some(EntityScope::Resource {
                            resource_id: id(8, 0),
                        }),
                        entity_type_name: None,
                        min_usage_s: Some(0.5),
                    },
                    sort: Sort {
                        key: EntitySortKey::UsageDuration,
                        dir: SortDir::Desc,
                    },
                    page: Some(PageParams { max: 100, page: 0 }),
                    application: OperatorFilter {
                        operator_ids: Vec::new(),
                    },
                },
                app_params: QueryFilter { query_id: QUERY_ID },
            })
            .unwrap();
        assert!(response.total >= 20);
        assert!(
            response
                .items
                .iter()
                .any(|entry| entry.usage_duration_s >= 1.0)
        );
    }
}
