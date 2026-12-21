// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::path::PathBuf;

use chrono::Local;
use comfy_table::{Attribute, Cell, CellAlignment, Color, Table, presets::UTF8_FULL};
use humansize::{BINARY, DECIMAL, format_size, format_size_i};
use quent_bench_types::{
    CaseResult as SharedCaseResult, Implementation, Language, Latency, Measurement, Throughput,
    frameworks::quent::Channel,
};
use serde::Serialize;

use crate::{
    BenchResult, EventShape,
    statistics::{BatchStatistics, LatencyStatistics, ThroughputStatistics},
    system::SystemProperties,
};

pub(crate) type CaseResult = SharedCaseResult<Implementation, String, EventShape>;

pub(crate) fn print_system(system: &SystemProperties) {
    let mut table = Table::new();
    table.use_stderr();
    table.load_style(UTF8_FULL);
    table.set_header([header("Property"), header("Value")]);
    for (property, value) in [
        (
            "Captured (Unix seconds)",
            system.captured_at_unix_seconds.to_string(),
        ),
        ("OS", system.os.to_owned()),
        ("OS version", available(system.os_version.as_deref())),
        ("Kernel", available(system.kernel_version.as_deref())),
        ("Architecture", system.architecture.to_owned()),
        ("CPU model", available(system.cpu_model.as_deref())),
        ("Logical CPUs", available(system.logical_cpu_count)),
        ("Physical cores", available(system.physical_core_count)),
        ("Available CPUs", available(system.available_cpu_count)),
        (
            "RAM",
            available(
                system
                    .total_memory_bytes
                    .map(|bytes| format_size(bytes, BINARY)),
            ),
        ),
        ("Rust compiler", available(system.rustc_version.as_deref())),
        ("Rust host", available(system.target_triple.as_deref())),
        ("Build profile", available(system.build_profile)),
        ("Git commit", available(system.git_commit.as_deref())),
        ("Git dirty", available(system.git_dirty)),
    ] {
        table.add_row([Cell::new(property).fg(Color::Cyan), Cell::new(value)]);
    }
    eprintln!("System properties:");
    eprintln!("{table}");
    eprintln!();
}

fn available(value: Option<impl std::fmt::Display>) -> String {
    value.map_or_else(|| "—".to_owned(), |value| value.to_string())
}

#[derive(Serialize)]
struct Report {
    system: SystemProperties,
    cases: Vec<ReportedCase>,
}

#[derive(Serialize)]
struct ReportedCase {
    implementation: Implementation,
    language: Language,
    exporter: Option<String>,
    event_shape: Option<EventShape>,
    threads: usize,
    child_pid: u32,
    #[serde(flatten)]
    measurement: ReportedMeasurement,
    batch_statistics: Option<BatchStatistics>,
}

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
enum ReportedMeasurement {
    Latency {
        #[serde(flatten)]
        raw: Latency,
        average_ns_per_iteration: f64,
    },
    Throughput(Throughput),
}

impl From<CaseResult> for ReportedCase {
    fn from(result: CaseResult) -> Self {
        let (measurement, batch_statistics) = match result.measurement {
            Measurement::Latency(raw) => {
                let stats = LatencyStatistics::from(&raw);
                (
                    ReportedMeasurement::Latency {
                        raw,
                        average_ns_per_iteration: stats.average_ns_per_iteration,
                    },
                    Some(stats.batch_statistics),
                )
            }
            Measurement::Throughput(raw) => (ReportedMeasurement::Throughput(raw), None),
        };
        Self {
            implementation: result.implementation,
            language: result.language,
            exporter: result.exporter,
            event_shape: result.event_shape,
            threads: result.threads,
            child_pid: result.child_pid,
            measurement,
            batch_statistics,
        }
    }
}

pub(crate) fn write(
    cases: Vec<CaseResult>,
    system: SystemProperties,
    output: Option<PathBuf>,
) -> BenchResult<()> {
    let report = Report {
        system,
        cases: cases.into_iter().map(ReportedCase::from).collect(),
    };
    let output = match output {
        Some(path) => path,
        None => default_output(),
    };
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(
        &output,
        format!("{}\n", serde_json::to_string_pretty(&report)?),
    )?;
    print_cases(&report.cases);
    println!("{}", output.display());
    Ok(())
}

fn print_cases(cases: &[ReportedCase]) {
    let latency = match cases.first().map(|case| &case.measurement) {
        Some(ReportedMeasurement::Latency { raw, .. }) => Some(raw),
        _ => None,
    };
    if let Some(result) = latency {
        let mut settings = Table::new();
        settings.use_stderr();
        settings.load_style(UTF8_FULL);
        settings.set_header([header("Setting"), header("Value")]);
        settings.add_row(vec![
            Cell::new("Measured batches").fg(Color::Cyan),
            Cell::new(result.num_batches),
        ]);
        settings.add_row(vec![
            Cell::new("Batch size").fg(Color::Cyan),
            Cell::new(format!("{} iterations/thread", result.batch_size)),
        ]);
        settings.add_row(vec![
            Cell::new("Warmup batches").fg(Color::Cyan),
            Cell::new(result.num_warmup_batches),
        ]);
        settings.add_row(vec![
            Cell::new("Requested spin pause").fg(Color::Cyan),
            Cell::new(format!("{} µs", result.batch_pause_interval_us)),
        ]);
        settings.add_row(vec![
            Cell::new("Preflight call").fg(Color::Cyan),
            Cell::new(if result.preflight_call {
                "enabled"
            } else {
                "disabled"
            }),
        ]);
        eprintln!("Run settings:");
        eprintln!("{settings}");
    }
    let mut table = Table::new();
    table.use_stderr();
    table.load_style(UTF8_FULL);
    let mut headers = vec!["Implementation", "Language", "Exporter", "Event", "Threads"];
    if latency.is_some() {
        headers.extend(["Calls", "Discarded", "Mean", "SD", "p50", "p95", "p99"]);
    } else {
        headers.extend(["Bursts", "Mean events/s", "Mean byte rate"]);
    }
    table.set_header(headers.into_iter().map(header));
    for result in cases {
        let mut row = vec![
            Cell::new(result.implementation.to_string()),
            Cell::new(result.language.as_ref()),
            Cell::new(result.exporter.as_deref().unwrap_or("—")),
            Cell::new(
                result
                    .event_shape
                    .as_ref()
                    .map(|shape| shape.as_ref())
                    .unwrap_or("—"),
            ),
            Cell::new(result.threads).set_alignment(CellAlignment::Right),
        ];
        if let (
            ReportedMeasurement::Latency {
                raw: result,
                average_ns_per_iteration,
            },
            Some(stats),
        ) = (&result.measurement, &result.batch_statistics)
        {
            row.extend([
                Cell::new(result.total_call_count).set_alignment(CellAlignment::Right),
                Cell::new(available(result.discarded_call_count))
                    .set_alignment(CellAlignment::Right),
                number(*average_ns_per_iteration),
                number(stats.standard_deviation_ns_per_iteration),
                number(stats.p50_ns_per_iteration),
                number(stats.p95_ns_per_iteration),
                number(stats.p99_ns_per_iteration),
            ]);
        }
        if let ReportedMeasurement::Throughput(raw) = &result.measurement {
            let rate = ThroughputStatistics::from(raw);
            row.extend([
                Cell::new(raw.bursts.len()).set_alignment(CellAlignment::Right),
                number(rate.events_per_second),
                Cell::new(format_size_i(rate.bytes_per_second, DECIMAL.suffix("/s")))
                    .set_alignment(CellAlignment::Right),
            ]);
        }
        table.add_row(
            row.into_iter()
                .map(|cell| cell.fg(implementation_color(result.implementation)))
                .collect::<Vec<_>>(),
        );
    }
    eprintln!();
    if latency.is_some() {
        eprintln!("Batch averages (ns / single instrumentation call; empty loop: ns / iteration):");
    }
    eprintln!("{table}");
}

fn header(label: &str) -> Cell {
    Cell::new(label)
        .fg(Color::Cyan)
        .add_attribute(Attribute::Bold)
}

fn implementation_color(implementation: Implementation) -> Color {
    match implementation {
        Implementation::EmptyLoopRs => Color::Yellow,
        Implementation::Quent(Channel::Tokio, _) => Color::Green,
        Implementation::Quent(Channel::PerThread, _) => Color::Blue,
    }
}

fn number(value: f64) -> Cell {
    Cell::new(format!("{value:.2}")).set_alignment(CellAlignment::Right)
}

fn default_output() -> PathBuf {
    let timestamp = Local::now().format("%Y-%m-%d-%H-%M-%S");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).with_file_name("results");
    root.join(format!(
        "results-{timestamp}-pid{}.json",
        std::process::id()
    ))
}
