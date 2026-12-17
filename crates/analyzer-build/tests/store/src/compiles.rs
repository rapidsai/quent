// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Checks that generated code compiles with optional build settings disabled.

#![allow(unused_imports, dead_code)]

include!(concat!(env!("OUT_DIR"), "/compile_options.rs"));

mod empty {
    include!(concat!(env!("OUT_DIR"), "/empty.rs"));
}

#[test]
fn builds_empty_model_store_from_no_events() {
    let store = empty::EmptyStore::try_from_events([]).unwrap();
    assert_eq!(store.time_span(), None);
}
