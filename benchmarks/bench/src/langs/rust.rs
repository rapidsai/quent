// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_bench_types::BenchmarkArgs;
use std::{num::NonZeroUsize, path::PathBuf, process::Command};

use crate::{
    BenchResult, SharedArgs,
    case::{CaseRunner, run_child},
    progress::BuildProgress,
    report::CaseResult,
};

/// Builds a Rust implementation in release mode and returns its executable path.
///
/// The Cargo subprocess inherits the caller's environment, including an active Pixi environment.
pub(crate) fn binary(package: &str, progress: &mut BuildProgress) -> BenchResult<PathBuf> {
    binary_with_features(package, package, &[], progress)
}

/// Build a package with a selected feature set and return its executable path.
pub(crate) fn binary_with_features(
    package: &str,
    label: &str,
    features: &[&str],
    progress: &mut BuildProgress,
) -> BenchResult<PathBuf> {
    progress.started(label);
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    // Abort the benchmark subprocess if a producer panics so its peers
    // cannot spin forever waiting for it at the barrier.
    command.env("CARGO_PROFILE_RELEASE_PANIC", "abort");
    command.args([
        "build",
        "--release",
        "-p",
        package,
        "--message-format=json-render-diagnostics",
    ]);
    for feature in features {
        command.args(["--features", feature]);
    }
    let output = command.current_dir(env!("CARGO_MANIFEST_DIR")).output()?;
    if !output.status.success() {
        return Err(format!(
            "failed to build Rust implementation: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let mut executable = None;
    for line in output.stdout.split(|byte| *byte == b'\n') {
        if let Ok(message) = serde_json::from_slice::<serde_json::Value>(line)
            && message["reason"] == "compiler-artifact"
            && message["target"]["name"] == package
            && let Some(path) = message["executable"].as_str()
        {
            executable = Some(PathBuf::from(path));
        }
    }
    let executable = executable.ok_or("Cargo did not report the Rust implementation binary")?;
    progress.completed(label);
    Ok(executable)
}

/// Defines one Rust empty-loop case for each requested thread count.
pub(crate) fn empty_loop_cases(
    shared: &SharedArgs,
    progress: &mut BuildProgress,
) -> BenchResult<Vec<Box<dyn CaseRunner>>> {
    let executable = binary("quent-bench-rust-empty-loop", progress)?;
    let mut cases = Vec::with_capacity(shared.threads.len());
    for threads in &shared.threads {
        cases.push(Box::new(EmptyLoopCase {
            executable: executable.clone(),
            threads: *threads,
        }) as Box<dyn CaseRunner>);
    }
    Ok(cases)
}

struct EmptyLoopCase {
    executable: PathBuf,
    threads: NonZeroUsize,
}

impl CaseRunner for EmptyLoopCase {
    fn label(&self) -> String {
        format!("empty-loop-rs, threads={}", self.threads)
    }

    fn run(&self, benchmark: BenchmarkArgs) -> BenchResult<CaseResult> {
        let mut command = Command::new(&self.executable);
        let BenchmarkArgs::Latency(batch) = benchmark else {
            return Err("empty loops require latency".into());
        };
        quent_bench_types::MeasurementArgs {
            threads: self.threads,
            batch,
        }
        .append_to_command(&mut command);
        run_child(command)
    }
}
