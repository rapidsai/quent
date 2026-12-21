// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! NVTX event payloads generated from the canonical Quent schema.

include!(concat!(env!("OUT_DIR"), "/nvtx_events.rs"));

impl quent_time::OrderKey for quent::nvtx::CaptureEvent {
    type Key = ();

    fn order_key(&self) {}
}
