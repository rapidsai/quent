// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

mod case;
mod frameworks;
mod langs;
mod progress;
mod report;
mod statistics;
mod system;

use std::{
    collections::BTreeSet,
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

use clap::{Parser, ValueEnum};
use quent_bench_types::{BatchArgs, BenchmarkArgs, EventShape, Language, ThroughputArgs};
use serde::{Deserialize, Serialize};

use case::CaseRunner;
use progress::{BuildProgress, ProgressLine};

type BenchResult<T> = Result<T, Box<dyn std::error::Error>>;

/// Selects an instrumentation framework for benchmark cases.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
enum Framework {
    Quent,
    // TODO(johanpel): Add other instrumentation frameworks to compare them
    // under the same workload.
}

impl Framework {
    /// Identifies the language used to deduplicate empty-loop cases across frameworks.
    fn language(self) -> Language {
        match self {
            Self::Quent => Language::Rust,
        }
    }
}

/// Run Quent benchmarks.
#[derive(Parser)]
enum Args {
    /// Measure generated instrumentation calls in isolated processes.
    #[command(subcommand)]
    Instrumentation(Instrumentation),
    // TODO(johanpel): Add analysis as a sibling subcommand with its own
    // measurements and options.
}

#[derive(clap::Subcommand)]
enum Instrumentation {
    /// Measure instrumentation latency in batches.
    Latency {
        #[command(flatten)]
        shared: SharedArgs,
        #[command(flatten)]
        batch: BatchArgs,
        /// Measure an empty loop for each selected language.
        #[arg(long)]
        empty_loop: bool,
    },
    /// Measure end-to-end file export throughput.
    Throughput {
        #[command(flatten)]
        shared: SharedArgs,
        #[command(flatten)]
        throughput: ThroughputArgs,
    },
}

#[derive(clap::Args)]
struct SharedArgs {
    /// Frameworks to benchmark.
    #[arg(long, value_enum, value_delimiter = ',', default_value = "quent")]
    frameworks: Vec<Framework>,
    /// Parent directory for temporary event files. Defaults to /dev/shm on Linux (tmpfs).
    #[arg(long, value_name = "PATH")]
    export_dir: Option<PathBuf>,
    /// Path for the JSON report.
    #[arg(long)]
    output: Option<PathBuf>,
    /// Exporter settings applied only to Quent cases.
    #[command(flatten)]
    quent: frameworks::quent::Args,
    #[arg(
        long,
        value_enum,
        value_delimiter = ',',
        default_value = "empty,u8,u64,short-string,long-string,all"
    )]
    event_shape: Vec<EventShape>,
    /// Producer counts. Defaults to the values in 1,2,4 that fit the available CPUs.
    #[arg(long, value_delimiter = ',')]
    threads: Vec<NonZeroUsize>,
}

impl SharedArgs {
    fn resolve_threads(&mut self, available: usize) -> BenchResult<()> {
        if self.threads.is_empty() {
            self.threads = [1, 2, 4]
                .into_iter()
                .filter(|&n| n <= available)
                .filter_map(NonZeroUsize::new)
                .collect();
        } else if let Some(n) = self.threads.iter().find(|n| n.get() > available) {
            return Err(format!(
                "requested {n} producers, exceeding available parallelism ({available}). \
                 Reduce --threads to at most {available}."
            )
            .into());
        }
        Ok(())
    }

    fn case_runners(
        &self,
        binaries: &Path,
        benchmark: BenchmarkArgs,
        empty_loop: bool,
    ) -> BenchResult<Vec<Box<dyn CaseRunner>>> {
        let mut runners = Vec::new();
        let languages = self
            .frameworks
            .iter()
            .map(|framework| framework.language())
            .collect::<BTreeSet<_>>();
        let framework_builds = self
            .frameworks
            .iter()
            .map(|framework| match framework {
                Framework::Quent => self.quent.build_count(),
            })
            .sum::<usize>();
        let mut builds =
            BuildProgress::new(framework_builds + if empty_loop { languages.len() } else { 0 });
        if empty_loop {
            for language in languages {
                match language {
                    Language::Rust => {
                        runners.extend(langs::rust::empty_loop_cases(self, &mut builds)?);
                    }
                }
            }
        }
        for framework in self.frameworks.iter().copied() {
            match framework {
                Framework::Quent => {
                    runners.extend(frameworks::quent::cases(
                        self,
                        benchmark,
                        binaries,
                        &mut builds,
                    )?);
                }
            }
        }
        builds.finish();
        Ok(runners)
    }
}

fn main() -> BenchResult<()> {
    let Args::Instrumentation(measurement) = Args::parse();
    let (mut shared, benchmark, empty_loop) = match measurement {
        Instrumentation::Latency {
            shared,
            batch,
            empty_loop,
        } => (shared, BenchmarkArgs::Latency(batch), empty_loop),
        Instrumentation::Throughput { shared, throughput } => {
            (shared, BenchmarkArgs::Throughput(throughput), false)
        }
    };
    let export_storage = if shared.quent.uses_file_exporter() {
        let (directory, storage) = system::export_directory(shared.export_dir.as_deref())?;
        shared.export_dir = Some(directory);
        Some(storage)
    } else {
        None
    };
    let system = system::properties(export_storage)?;
    let available = system
        .available_cpu_count
        .ok_or("cannot determine available parallelism")?;
    shared.resolve_threads(available)?;
    let binaries = tempfile::tempdir()?;
    let runners = shared.case_runners(binaries.path(), benchmark, empty_loop)?;
    let total = runners.len();
    let mut cases = Vec::with_capacity(total);
    let mut progress = ProgressLine::new();
    for (index, runner) in runners.into_iter().enumerate() {
        progress.update(&format!(
            "Running case ({}/{total}): {}",
            index + 1,
            runner.label()
        ));
        cases.push(runner.run(benchmark)?);
    }
    progress.update(&format!(
        "Running case ({total}/{total}): all runs completed"
    ));
    progress.finish();

    report::print_system(&system);
    report::write(cases, system, shared.output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instrumentation(args: &[&str]) -> Result<Instrumentation, clap::Error> {
        let Args::Instrumentation(measurement) = Args::try_parse_from(
            ["quent-bench", "instrumentation"]
                .into_iter()
                .chain(args.iter().copied()),
        )?;
        Ok(measurement)
    }

    #[test]
    fn options_are_scoped_to_the_selected_benchmark() {
        assert!(Args::try_parse_from(["quent-bench"]).is_err());
        assert!(instrumentation(&[]).is_err());
        let Instrumentation::Throughput { throughput, .. } =
            instrumentation(&["throughput", "--events", "10"]).unwrap()
        else {
            unreachable!()
        };
        assert_eq!(throughput.bursts.get(), 1);
        assert!(instrumentation(&["throughput", "--bursts", "0"]).is_err());
        assert!(instrumentation(&["latency", "--bursts", "2"]).is_err());
        assert!(instrumentation(&["latency", "--events", "10"]).is_err());
        assert!(instrumentation(&["throughput", "--empty-loop"]).is_err());
        assert!(instrumentation(&["throughput", "--batch-size", "10"]).is_err());
        assert!(instrumentation(&["throughput", "--events", "0"]).is_err());
    }

    #[test]
    fn defaults_use_only_available_cpus() {
        let Instrumentation::Latency { mut shared, .. } = instrumentation(&["latency"]).unwrap()
        else {
            unreachable!()
        };
        shared.resolve_threads(2).unwrap();
        assert_eq!(
            shared.threads,
            [1, 2].map(|n| NonZeroUsize::new(n).unwrap())
        );
    }

    #[test]
    fn explicit_oversubscription_is_rejected() {
        let Instrumentation::Throughput { mut shared, .. } =
            instrumentation(&["throughput", "--threads", "1,2,4"]).unwrap()
        else {
            unreachable!()
        };
        let error = shared.resolve_threads(2).unwrap_err();
        assert!(error.to_string().contains("requested 4 producers"));
    }
}
