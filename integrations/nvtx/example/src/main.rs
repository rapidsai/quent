// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

#[allow(unused)]
mod instrumentation {
    include!(concat!(env!("OUT_DIR"), "/nvtx_example.rs"));
}

use instrumentation::{
    Context, NvtxExample, NvtxExampleEvent, Process, Thread, quent::nvtx::Capture,
};
use quent_instrumentation::EventCallback;
use quent_nvtx_bridge::CaptureGuard;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let printer = EventCallback::<NvtxExampleEvent>::new(|event| {
        println!("[{} @ {}] {:?}", event.id, event.timestamp, event.data);
    });
    let context = Context::<NvtxExample>::try_new(printer)?;
    let mut process = context.observer::<Process>().handle();
    process.started(instrumentation::quent::os::Process {
        native_id: std::process::id(),
    })?;
    let capture =
        CaptureGuard::install(context.observer::<Capture>(), process.as_any_entity_ref())?;

    let mut thread = context.observer::<Thread>().handle();
    let process_ref = process.as_entity_ref();
    std::thread::spawn(move || {
        // SAFETY: SYS_gettid takes no arguments and returns the caller's thread ID.
        let native_id = unsafe { libc::syscall(libc::SYS_gettid) } as u64;
        thread.started(
            instrumentation::quent::os::Thread { native_id },
            process_ref,
        )?;
        nvtx::mark(c"started");
        let _range = nvtx::LocalRange::new(c"work");
        Ok::<(), quent_instrumentation::HandleError>(())
    })
    .join()
    .expect("worker panicked")?;

    drop(capture);
    Ok(())
}
