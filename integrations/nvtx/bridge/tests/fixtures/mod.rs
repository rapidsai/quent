// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_events::Event;
use quent_instrumentation::{Context, EventCallback};
use quent_nvtx_bridge::CaptureGuard;
use quent_nvtx_events::quent::nvtx::CaptureEvent;

#[allow(unused)]
pub mod application {
    include!(concat!(env!("OUT_DIR"), "/nvtx_capture.rs"));
}

pub type ApplicationContext = Context<application::NvtxCapture>;
pub use application::quent::nvtx::Capture;

pub fn context(
    callback: impl Fn(Event<CaptureEvent>) + Send + Sync + 'static,
) -> ApplicationContext {
    ApplicationContext::try_new(EventCallback::<application::NvtxCaptureEvent>::new(
        move |event| {
            if let application::NvtxCaptureEvent::Quent(application::quent::QuentEvent::Nvtx(
                application::quent::nvtx::NvtxEvent::Capture(data),
            )) = event.data
            {
                callback(Event::new(event.id, event.timestamp, data));
            }
        },
    ))
    .unwrap()
}

#[allow(dead_code)]
pub fn start(
    callback: impl Fn(Event<CaptureEvent>) + Send + Sync + 'static,
) -> (ApplicationContext, CaptureGuard) {
    let context = context(move |event| {
        if !matches!(event.data, CaptureEvent::Initialized { .. }) {
            callback(event);
        }
    });
    let mut process = context.observer::<application::Process>().handle();
    process
        .started(application::quent::os::Process {
            native_id: std::process::id(),
        })
        .unwrap();
    let capture =
        CaptureGuard::install(context.observer::<Capture>(), process.as_any_entity_ref()).unwrap();
    (context, capture)
}
