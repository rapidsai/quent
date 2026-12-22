// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

mod measure;
mod models;
mod verify;

use clap::Parser;
use quent_bench_rust_common::BenchResult;
use quent_bench_types::{
    BenchmarkArgs, CaseResult as SharedCaseResult, EventShape, Implementation,
    frameworks::quent::Exporter,
};

type CaseResult = SharedCaseResult<Implementation, Exporter, EventShape>;

#[derive(Parser)]
struct Args {
    #[arg(long, value_enum)]
    event_shape: EventShape,
    #[arg(long)]
    threads: std::num::NonZeroUsize,
    #[arg(long, value_enum)]
    exporter: Exporter,
    #[arg(long)]
    export_dir: Option<std::path::PathBuf>,
    #[command(subcommand)]
    benchmark: BenchmarkArgs,
}

fn main() -> BenchResult<()> {
    let args = Args::parse();
    let result = measure::run_case(&args)?;
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}
