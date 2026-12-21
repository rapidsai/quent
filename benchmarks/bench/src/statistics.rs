// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_bench_types::{Latency, Throughput};
use serde::Serialize;
use statrs::statistics::{Data, OrderStatistics, Statistics};

pub(crate) struct LatencyStatistics {
    pub(crate) average_ns_per_iteration: f64,
    pub(crate) batch_statistics: BatchStatistics,
}

#[derive(Serialize)]
pub(crate) struct BatchStatistics {
    pub(crate) standard_deviation_ns_per_iteration: f64,
    pub(crate) p50_ns_per_iteration: f64,
    pub(crate) p95_ns_per_iteration: f64,
    pub(crate) p99_ns_per_iteration: f64,
}

impl From<&Latency> for LatencyStatistics {
    fn from(raw: &Latency) -> Self {
        let threads = raw.thread_batch_elapsed_ns.len() as f64;
        let batches = (0..raw.num_batches)
            .map(|batch| {
                raw.thread_batch_elapsed_ns
                    .iter()
                    .map(|thread| thread[batch] as f64)
                    .sum::<f64>()
                    / threads
                    / raw.batch_size as f64
            })
            .collect::<Vec<_>>();
        let average_ns_per_iteration = raw
            .thread_batch_elapsed_ns
            .iter()
            .flatten()
            .map(|duration| *duration as f64)
            .sum::<f64>()
            / threads
            / raw.num_batches as f64
            / raw.batch_size as f64;
        let standard_deviation_ns_per_iteration = if batches.len() > 1 {
            batches.as_slice().std_dev()
        } else {
            0.0
        };
        let mut values = Data::new(batches);
        // Use order statistics to retain nearest-rank percentiles without interpolation.
        let mut percentile =
            |percent: usize| values.order_statistic((raw.num_batches * percent).div_ceil(100));
        Self {
            average_ns_per_iteration,
            batch_statistics: BatchStatistics {
                standard_deviation_ns_per_iteration,
                p50_ns_per_iteration: percentile(50),
                p95_ns_per_iteration: percentile(95),
                p99_ns_per_iteration: percentile(99),
            },
        }
    }
}

pub(crate) struct ThroughputStatistics {
    pub(crate) events_per_second: f64,
    pub(crate) bytes_per_second: f64,
}

impl From<&Throughput> for ThroughputStatistics {
    fn from(raw: &Throughput) -> Self {
        let mut events_per_second = 0.0;
        let mut bytes_per_second = 0.0;
        for burst in &raw.bursts {
            let elapsed_ns = burst.elapsed_ns.get() as f64;
            events_per_second += raw.events as f64 * 1e9 / elapsed_ns;
            bytes_per_second += burst.bytes as f64 * 1e9 / elapsed_ns;
        }
        let count = raw.bursts.len() as f64;
        Self {
            events_per_second: events_per_second / count,
            bytes_per_second: bytes_per_second / count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latency_uses_one_average_per_batch_across_all_producers() {
        let raw = Latency {
            num_batches: 3,
            batch_size: 2,
            num_warmup_batches: 1,
            batch_pause_interval_us: 40,
            preflight_call: true,
            total_call_count: 18,
            discarded_call_count: Some(0),
            thread_batch_elapsed_ns: vec![vec![3, 10, 4], vec![1, 2, 4]],
        };
        let stats = LatencyStatistics::from(&raw);
        assert_eq!(stats.average_ns_per_iteration, 2.0);
        let batch = stats.batch_statistics;
        assert_eq!(batch.standard_deviation_ns_per_iteration, 1.0);
        assert_eq!(batch.p50_ns_per_iteration, 2.0);
        assert_eq!(batch.p95_ns_per_iteration, 3.0);
        assert_eq!(batch.p99_ns_per_iteration, 3.0);
    }

    #[test]
    fn throughput_averages_individual_burst_rates() {
        use quent_bench_types::Burst;
        let stats = ThroughputStatistics::from(&Throughput {
            events: 17,
            bursts: vec![
                Burst {
                    elapsed_ns: std::num::NonZeroU64::new(400_000_000).unwrap(),
                    bytes: 640,
                },
                Burst {
                    elapsed_ns: std::num::NonZeroU64::new(200_000_000).unwrap(),
                    bytes: 600,
                },
            ],
        });
        assert_eq!(stats.events_per_second, 63.75);
        assert_eq!(stats.bytes_per_second, 2300.0);
    }
}
