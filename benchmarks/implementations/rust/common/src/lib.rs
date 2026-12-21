// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

mod barrier;
pub mod latency;
pub mod throughput;

pub type BenchResult<T> = Result<T, Box<dyn std::error::Error>>;
