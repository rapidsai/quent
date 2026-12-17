// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_full_instrumentation::{
    App, Checksum, Cluster, Context, Decompressed, Details, DynamicAttributes, FileStats,
    MemoryPool, MemoryPoolBounds, MemoryPoolUsage, Pipeline, Queue, QueueDepth, QueueUsage, Stage,
    StageEdge, Task, Thread, ThreadUsage, Worker, WorkerLog, quent::os,
};
use quent_instrumentation::{ExporterOptions, FileSystemExporterOptions, FileSystemFormat, Uuid};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", record()?);
    Ok(())
}

fn record() -> Result<Uuid, Box<dyn std::error::Error>> {
    let context = Context::<App>::try_new(ExporterOptions::FileSystem(
        FileSystemExporterOptions::new(FileSystemFormat::Ndjson, "./events".into()),
    ))?;

    // The context generates its own id and writes events under `root/<id>/`.
    // Reuse it as the root entity id.
    let id = context.id();
    let mut cluster = context.observer::<Cluster>().handle_with_id(id);
    cluster.declaration("example_cluster")?;

    // Spawn a worker.
    let mut custom = DynamicAttributes::new();
    custom.add("threads", 256_u64);
    let mut worker = context.observer::<Worker>().handle();
    worker.declaration(
        "worker_0",
        cluster.as_entity_ref(),
        Details {
            version: "42.1.2".to_owned(),
            custom,
        },
    )?;

    worker.os_identified(
        os::Process {
            native_id: std::process::id(),
        },
        os::Thread {
            native_id: current_native_thread_id()?,
        },
    )?;

    // Construct a queue with no known upper bound.
    let mut queue = context.observer::<Queue>().handle();
    queue.declaration("my_queue", worker.as_entity_ref())?;

    let mut queue_depth = context.observer::<QueueDepth>().handle();
    queue_depth.initialized(queue.as_entity_ref())?;

    let mut pipeline = context.observer::<Pipeline>().handle();
    pipeline.created(worker.as_entity_ref())?;
    let mut checksum = context.observer::<Stage>().handle();
    checksum.declared(pipeline.as_entity_ref(), "checksum")?;
    let mut decompress = context.observer::<Stage>().handle();
    decompress.declared(pipeline.as_entity_ref(), "decompress")?;
    context.observer::<StageEdge>().handle().connected(
        pipeline.as_entity_ref(),
        checksum.as_entity_ref(),
        decompress.as_entity_ref(),
    )?;

    // Construct and resize a memory pool.
    let mut memory = context.observer::<MemoryPool>().handle();
    memory.declaration(
        "my_memory_pool",
        worker.as_entity_ref(),
        MemoryPoolBounds { bytes: 1337 },
    )?;
    memory.resized(MemoryPoolBounds { bytes: 2048 })?;

    // Spawn a thread.
    let thread = context
        .observer::<Thread>()
        .handle()
        .idle(worker.as_entity_ref())
        .active();

    let mut log = context.observer::<WorkerLog>().handle();
    log.initialized(worker.as_entity_ref())?;
    log.info("ready to operate")?;

    // Multi-event entities can emit their events independently.
    let mut file_stats = context.observer::<FileStats>().handle();
    file_stats.checksum(
        Checksum {
            algorithm: "sha256".to_owned(),
            value: "abc123def456".to_owned(),
        },
        worker.as_entity_ref(),
    )?;
    file_stats.decompressed(Decompressed {
        algorithm: "snappy".to_owned(),
        ratio: 0.4,
    })?;

    // Queue and execute a task with typed resource usage claims.
    let task = context.observer::<Task>().handle().queued(
        "my_task_31415",
        1,
        worker.as_entity_ref(),
        Some(queue.as_entity_ref_with(QueueUsage { entries: 1 })),
    );
    queue_depth.observed(1)?;
    log.warning("task waiting in queue")?;
    let task = task.computing(Some(thread.as_entity_ref_with(ThreadUsage)), None);
    queue_depth.observed(0)?;
    task.computing(
        Some(thread.as_entity_ref_with(ThreadUsage)),
        Some(memory.as_entity_ref_with(MemoryPoolUsage { bytes: 1024 })),
    )
    .exit();
    thread.idle(worker.as_entity_ref()).exit();

    Ok(id)
}

#[cfg(target_os = "linux")]
fn current_native_thread_id() -> std::io::Result<u64> {
    // SAFETY: `gettid` takes no arguments and returns the caller's kernel task ID.
    let native_id = unsafe { libc::syscall(libc::SYS_gettid) };
    if native_id < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(native_id as u64)
    }
}

#[cfg(target_os = "macos")]
fn current_native_thread_id() -> std::io::Result<u64> {
    let mut native_id = 0;
    // SAFETY: A null thread selects the calling thread, and `native_id` is writable.
    let result = unsafe { libc::pthread_threadid_np(0, &mut native_id) };
    if result == 0 {
        Ok(native_id)
    } else {
        Err(std::io::Error::from_raw_os_error(result))
    }
}

#[cfg(windows)]
fn current_native_thread_id() -> std::io::Result<u64> {
    // SAFETY: `GetCurrentThreadId` has no preconditions.
    Ok(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }.into())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn current_native_thread_id() -> std::io::Result<u64> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "native thread IDs are unsupported on this platform",
    ))
}
