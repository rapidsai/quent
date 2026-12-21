// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::{convert::Infallible, hint::black_box};

use clap::Parser;
use quent_bench_rust_common::{BenchResult, latency};
use quent_bench_types::{
    CaseResult, Implementation, Language, Latency, Measurement, MeasurementArgs,
};

#[derive(Parser)]
struct Args {
    #[command(flatten)]
    workload: MeasurementArgs,
}

fn main() -> BenchResult<()> {
    let args = Args::parse();
    let durations = latency::measure_threads(
        args.workload,
        || (),
        |_| (),
        |_, ()| {
            black_box(());
            Ok::<(), Infallible>(())
        },
    )?;
    let result: CaseResult<Implementation, &str, &str> = CaseResult {
        implementation: Implementation::EmptyLoopRs,
        language: Language::Rust,
        exporter: None,
        event_shape: None,
        threads: args.workload.threads.get(),
        child_pid: std::process::id(),
        measurement: Measurement::Latency(Latency::try_new(args.workload, durations, None)?),
    };
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}
