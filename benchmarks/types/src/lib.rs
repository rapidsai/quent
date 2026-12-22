// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::{
    fmt,
    num::{NonZeroU64, NonZeroUsize},
    process::Command,
};

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

pub mod frameworks;

use frameworks::quent::{Channel, Clock, variant_label};

/// Workload for one benchmark implementation.
#[derive(clap::Subcommand, Clone, Copy)]
pub enum BenchmarkArgs {
    Latency(BatchArgs),
    Throughput(ThroughputArgs),
}

/// Settings for independent throughput bursts.
#[derive(clap::Args, Clone, Copy)]
pub struct ThroughputArgs {
    /// Independent bursts per configuration.
    #[arg(long, default_value = "1")]
    pub bursts: NonZeroUsize,
    /// Events per producer thread in each burst.
    #[arg(long, default_value = "100000")]
    pub events: NonZeroU64,
}

/// Shared batch settings for benchmark command-line interfaces.
#[derive(clap::Args, Clone, Copy)]
pub struct BatchArgs {
    /// Number of measured batches per thread.
    #[arg(long, default_value = "1000")]
    pub num_batches: NonZeroUsize,
    /// Number of calls or empty-loop iterations per thread in each batch.
    #[arg(long, default_value = "60")]
    pub batch_size: NonZeroU64,
    /// Number of untimed batches per thread before measurement.
    #[arg(long, default_value_t = 10)]
    pub num_warmup_batches: usize,
    /// Minimum busy-wait between batches in microseconds (zero disables it).
    #[arg(long = "batch-pause-us", default_value_t = 40)]
    pub batch_pause_interval_us: u64,
    /// Skip the untimed preflight call made by each thread before its batches.
    #[arg(long)]
    pub no_preflight_call: bool,
}

impl BatchArgs {
    /// Appends the batch settings to a benchmark implementation command.
    pub fn append_to_command(&self, command: &mut Command) {
        command
            .args(["--num-batches", &self.num_batches.to_string()])
            .args(["--batch-size", &self.batch_size.to_string()])
            .args(["--num-warmup-batches", &self.num_warmup_batches.to_string()])
            .args([
                "--batch-pause-us",
                &self.batch_pause_interval_us.to_string(),
            ]);
        if self.no_preflight_call {
            command.arg("--no-preflight-call");
        }
    }
}

/// Measurement settings for one benchmark process and its concurrent caller threads.
#[derive(clap::Args, Clone, Copy)]
pub struct MeasurementArgs {
    #[arg(long)]
    pub threads: NonZeroUsize,
    #[command(flatten)]
    pub batch: BatchArgs,
}

impl MeasurementArgs {
    /// Appends this process's measurement settings to a benchmark implementation command.
    pub fn append_to_command(&self, command: &mut Command) {
        command.args(["--threads", &self.threads.to_string()]);
        self.batch.append_to_command(command);
    }

    /// Returns all attempted calls or empty-loop iterations, including warmup and optional preflight work.
    pub fn total_call_count(&self) -> Option<u64> {
        let batches = u64::try_from(self.batch.num_batches.get())
            .ok()?
            .checked_add(u64::try_from(self.batch.num_warmup_batches).ok()?)?;
        let calls_per_thread = batches
            .checked_mul(self.batch.batch_size.get())?
            .checked_add(u64::from(!self.batch.no_preflight_call))?;
        u64::try_from(self.threads.get())
            .ok()?
            .checked_mul(calls_per_thread)
    }
}

/// Identifies the implementation language of a benchmark case.
#[derive(
    Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize, strum::AsRefStr,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum Language {
    Rust,
    // TODO(johanpel): Add language variants as benchmarks for other bindings
    // become available.
}

/// Identifies the implementation that produced a benchmark result.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Implementation {
    EmptyLoopRs,
    Quent(Channel, Clock),
}

impl fmt::Display for Implementation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLoopRs => formatter.write_str("empty-loop-rs"),
            Self::Quent(channel, clock) => formatter.write_str(&variant_label(*channel, *clock)),
        }
    }
}

/// Selects the explicit attributes of each benchmark event.
///
/// Payload index `i` advances from zero across batches, including warmup batches;
/// the optional preflight call uses `i = 0`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ValueEnum, strum::AsRefStr)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum EventShape {
    /// Adds no explicit attributes.
    Empty,
    /// Adds `value: u8` set to `i mod 256`.
    U8,
    /// Adds `value: u64` set to `i`.
    U64,
    /// Adds `value: string` containing `"s"` repeated `8 + (i mod 9)` times.
    ShortString,
    /// Adds `value: string` containing `"l"` repeated `128 + (i mod 129)` times.
    LongString,
    /// Adds `small`, `large`, `short`, and `long` with the values of the four shapes above.
    All,
}

/// Records the settings and measurements of one child-process case.
///
/// - `I`: Implementation identifier type.
/// - `E`: Event exporting mechanism identifier type.
/// - `S`: Event shape identifier type.
#[derive(Debug, Deserialize, Serialize)]
pub struct CaseResult<I, E, S> {
    /// Names the benchmark implementation.
    pub implementation: I,
    /// Language of the implementation executable.
    pub language: Language,
    /// Identifies how events are handled, or `None` when no output mechanism applies.
    pub exporter: Option<E>,
    /// Selects the event shape, or `None` when the case emits no event.
    pub event_shape: Option<S>,
    /// Number of threads making concurrent calls.
    pub threads: usize,
    /// Process ID of the child that measured this case.
    pub child_pid: u32,
    #[serde(flatten)]
    pub measurement: Measurement,
}

/// Result of the selected benchmark.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Measurement {
    Latency(Latency),
    Throughput(Throughput),
}

/// Batch timings and call counts for a latency measurement.
#[derive(Debug, Deserialize, Serialize)]
pub struct Latency {
    /// Number of batches retained in the measurements.
    pub num_batches: usize,
    /// Number of calls or empty-loop iterations per thread in each batch.
    pub batch_size: u64,
    /// Number of initial batches excluded from the measurements.
    pub num_warmup_batches: usize,
    /// Minimum requested pause between batches, in microseconds.
    pub batch_pause_interval_us: u64,
    /// Whether each thread made one untimed call or empty-loop iteration before batching.
    pub preflight_call: bool,
    /// Attempted calls or empty-loop iterations across all threads, including warmup and preflight.
    pub total_call_count: u64,
    /// Calls whose events were not retained; `None` for empty loops or unknown counts.
    pub discarded_call_count: Option<u64>,
    /// Elapsed nanoseconds for each measured batch, grouped by thread in spawn order.
    pub thread_batch_elapsed_ns: Vec<Vec<u64>>,
}

/// File export measurements for one configuration.
#[derive(Debug, Deserialize, Serialize)]
pub struct Throughput {
    /// Verified event count across all producers in each burst.
    pub events: u64,
    pub bursts: Vec<Burst>,
}

/// One continuous burst, including pipeline drain.
#[derive(Debug, Deserialize, Serialize)]
pub struct Burst {
    pub elapsed_ns: NonZeroU64,
    pub bytes: u64,
}

impl Latency {
    /// Builds a latency result from the workload and measured batch durations.
    ///
    /// # Errors
    ///
    /// Returns an error if the total call count overflows `u64` or the discarded count exceeds it.
    pub fn try_new(
        workload: MeasurementArgs,
        thread_batch_elapsed_ns: Vec<Vec<u64>>,
        discarded_call_count: Option<u64>,
    ) -> Result<Self, &'static str> {
        let total_call_count = workload
            .total_call_count()
            .ok_or("total call count overflows u64")?;
        if discarded_call_count.is_some_and(|count| count > total_call_count) {
            return Err("discarded call count exceeds total call count");
        }
        Ok(Self {
            num_batches: workload.batch.num_batches.get(),
            batch_size: workload.batch.batch_size.get(),
            num_warmup_batches: workload.batch.num_warmup_batches,
            batch_pause_interval_us: workload.batch.batch_pause_interval_us,
            preflight_call: !workload.batch.no_preflight_call,
            total_call_count,
            discarded_call_count,
            thread_batch_elapsed_ns,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Channel, Clock, Implementation, Throughput};

    #[test]
    fn throughput_requires_positive_elapsed_nanoseconds() {
        let mut raw =
            serde_json::json!({ "events": 17, "bursts": [{ "bytes": 640, "elapsed_ns": 0 }] });
        assert!(serde_json::from_value::<Throughput>(raw.clone()).is_err());
        raw["bursts"][0]["elapsed_ns"] = 1.into();
        let measurement = serde_json::from_value::<Throughput>(raw.clone()).unwrap();
        assert_eq!(serde_json::to_value(measurement).unwrap(), raw);
    }

    #[test]
    fn implementation_round_trips_with_derived_serde() {
        for (implementation, label, json) in [
            (
                Implementation::EmptyLoopRs,
                "empty-loop-rs",
                r#""empty-loop-rs""#,
            ),
            (
                Implementation::Quent(Channel::Tokio, Clock::Std),
                "quent",
                r#"{"quent":["tokio","std"]}"#,
            ),
            (
                Implementation::Quent(Channel::PerThread, Clock::Std),
                "quent-pt",
                r#"{"quent":["per-thread","std"]}"#,
            ),
            (
                Implementation::Quent(Channel::Tokio, Clock::Quanta),
                "quent-quanta",
                r#"{"quent":["tokio","quanta"]}"#,
            ),
            (
                Implementation::Quent(Channel::PerThread, Clock::Quanta),
                "quent-pt-quanta",
                r#"{"quent":["per-thread","quanta"]}"#,
            ),
        ] {
            assert_eq!(implementation.to_string(), label);
            assert_eq!(serde_json::to_string(&implementation).unwrap(), json);
            assert_eq!(
                serde_json::from_str::<Implementation>(json).unwrap(),
                implementation
            );
        }
    }
}
