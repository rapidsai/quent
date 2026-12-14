// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Binned timelines for resource utilization.

use std::{collections::hash_map::Entry, hash::Hash};

use quent_events::Uuid;
use quent_time::{SpanNanoSec, TimeError, TimeNanoSec, bin::BinnedSpan};
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};

use super::{CapacityDecl, CapacityKind, CapacityValue};

/// A claim could not be added to a resource timeline.
#[derive(Debug, thiserror::Error)]
#[error("unknown resource capacity `{0}`")]
pub struct UnknownCapacity(pub &'static str);

const NANOSECONDS_PER_SECOND: f64 = 1e9;

/// Defensive limit on the number of bins per resource timeline series.
///
/// Rejecting larger requests guards against:
///
/// - Oversized allocations for each series.
/// - Excessive bin updates for a single capacity value.
/// - Truncation when converting the bin count to `usize` on 32-bit targets.
///
/// The limit rounds the 7,680-pixel width of an 8K desktop display up to a
/// power of two. Quent's Query Engine UI currently requests 200 bins.
pub const MAX_TIMELINE_BINS: u64 = 8_192;

struct ResourceBins {
    kind: CapacityKind,
    bins: Vec<f64>,
}

impl ResourceBins {
    fn new(config: BinnedSpan, kind: CapacityKind) -> Self {
        Self {
            kind,
            bins: vec![0.0; config.num_bins().get() as usize],
        }
    }

    fn push(&mut self, config: BinnedSpan, span: SpanNanoSec, value: u64) {
        if span.duration() == 0 {
            return;
        }

        let value = match self.kind {
            CapacityKind::Occupancy => value as f64,
            CapacityKind::Rate => value as f64 / span.duration() as f64,
        };
        for (index, fraction) in config.iter_overlap_fractions(&span) {
            self.bins[index as usize] += fraction * value;
        }
    }

    fn finish(mut self) -> Vec<f64> {
        if self.kind == CapacityKind::Rate {
            for value in &mut self.bins {
                *value *= NANOSECONDS_PER_SECOND;
            }
        }
        self.bins
    }
}

/// Resolve capacity kinds once per series; keep overlap mechanics shared.
struct ResourceAggregator<'a, K> {
    config: BinnedSpan,
    capacities: &'a [CapacityDecl],
    bins: HashMap<K, ResourceBins>,
}

impl<'a, K: Eq + Hash> ResourceAggregator<'a, K> {
    fn try_new(config: BinnedSpan, capacities: &'a [CapacityDecl]) -> quent_time::Result<Self> {
        if config.num_bins().get() > MAX_TIMELINE_BINS {
            return Err(TimeError::InvalidArgument(format!(
                "resource timeline bin count {} exceeds the limit of {MAX_TIMELINE_BINS}",
                config.num_bins()
            )));
        }

        Ok(Self {
            config,
            capacities,
            bins: HashMap::default(),
        })
    }

    fn try_push(
        &mut self,
        span: SpanNanoSec,
        key: K,
        capacity: CapacityValue,
    ) -> Result<(), UnknownCapacity> {
        // The immutable declaration fixes the unit for every usage in this series.
        let bins = match self.bins.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let kind = self
                    .capacities
                    .iter()
                    .find(|decl| decl.name == capacity.capacity)
                    .ok_or(UnknownCapacity(capacity.capacity))?
                    .kind;
                entry.insert(ResourceBins::new(self.config, kind))
            }
        };
        bins.push(self.config, span, capacity.value);
        Ok(())
    }

    fn finish(self) -> HashMap<K, Vec<f64>> {
        self.bins
            .into_iter()
            .map(|(key, bins)| (key, bins.finish()))
            .collect()
    }
}

/// Time-weighted capacity values in each bin. Rates are expressed per second.
#[derive(Clone, Debug)]
pub struct ResourceTimeline {
    pub config: BinnedSpan,
    pub data: HashMap<&'static str, Vec<f64>>,
    pub long_entities: Vec<Uuid>,
}

/// Time-weighted capacity values grouped by an application-defined key.
#[derive(Clone, Debug)]
pub struct ResourceTimelineByKey<K> {
    pub config: BinnedSpan,
    pub data: HashMap<(K, &'static str), Vec<f64>>,
    pub long_entities: Vec<Uuid>,
}

/// Aggregates capacity values over their claim spans.
pub struct ResourceTimelineBuilder<'a> {
    aggregator: ResourceAggregator<'a, &'static str>,
    long_entities: HashSet<Uuid>,
    long_entities_threshold: Option<TimeNanoSec>,
}

impl<'a> ResourceTimelineBuilder<'a> {
    /// Creates a resource timeline builder.
    ///
    /// # Errors
    ///
    /// Returns an error if the bin count exceeds [`MAX_TIMELINE_BINS`].
    pub fn try_new(
        capacities: &'a [CapacityDecl],
        config: BinnedSpan,
        long_entities_threshold: Option<TimeNanoSec>,
    ) -> quent_time::Result<Self> {
        Ok(Self {
            aggregator: ResourceAggregator::try_new(config, capacities)?,
            long_entities: HashSet::default(),
            long_entities_threshold,
        })
    }

    /// Adds the given entity's capacity values over the claim span.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownCapacity`] if a value names an undeclared capacity.
    /// Values processed before the unknown capacity remain applied, so retrying
    /// the full claim can count those values twice. Only successful calls can
    /// add an entry to `long_entities`.
    pub fn try_push(
        &mut self,
        entity_id: Uuid,
        span: SpanNanoSec,
        capacities: impl IntoIterator<Item = CapacityValue>,
    ) -> Result<(), UnknownCapacity> {
        for capacity in capacities {
            self.aggregator
                .try_push(span, capacity.capacity, capacity)?;
        }

        if let Some(threshold) = self.long_entities_threshold
            && span.duration() > threshold
            && span.intersects(&self.aggregator.config.span)
        {
            self.long_entities.insert(entity_id);
        }
        Ok(())
    }

    pub fn build(self) -> ResourceTimeline {
        ResourceTimeline {
            config: self.aggregator.config,
            data: self.aggregator.finish(),
            long_entities: self.long_entities.into_iter().collect(),
        }
    }
}

/// Aggregates capacity values by a key such as the state name.
pub struct ResourceTimelineByKeyBuilder<'a, K> {
    aggregator: ResourceAggregator<'a, (K, &'static str)>,
    long_entities: HashSet<Uuid>,
    long_entities_threshold: Option<TimeNanoSec>,
}

impl<'a, K> ResourceTimelineByKeyBuilder<'a, K>
where
    K: Eq + Hash + Clone,
{
    /// Creates a keyed resource timeline builder.
    ///
    /// # Errors
    ///
    /// Returns an error if the bin count exceeds [`MAX_TIMELINE_BINS`].
    pub fn try_new(
        capacities: &'a [CapacityDecl],
        config: BinnedSpan,
        long_entities_threshold: Option<TimeNanoSec>,
    ) -> quent_time::Result<Self> {
        Ok(Self {
            aggregator: ResourceAggregator::try_new(config, capacities)?,
            long_entities: HashSet::default(),
            long_entities_threshold,
        })
    }

    /// Adds the given entity's capacity values over the claim span.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownCapacity`] if a value names an undeclared capacity.
    /// Values processed before the unknown capacity remain applied, so retrying
    /// the full claim can count those values twice. Only successful calls can
    /// add an entry to `long_entities`.
    pub fn try_push(
        &mut self,
        key: K,
        entity_id: Uuid,
        span: SpanNanoSec,
        capacities: impl IntoIterator<Item = CapacityValue>,
    ) -> Result<(), UnknownCapacity> {
        for capacity in capacities {
            self.aggregator
                .try_push(span, (key.clone(), capacity.capacity), capacity)?;
        }

        if let Some(threshold) = self.long_entities_threshold
            && span.duration() > threshold
            && span.intersects(&self.aggregator.config.span)
        {
            self.long_entities.insert(entity_id);
        }
        Ok(())
    }

    pub fn build(self) -> ResourceTimelineByKey<K> {
        ResourceTimelineByKey {
            config: self.aggregator.config,
            data: self.aggregator.finish(),
            long_entities: self.long_entities.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZero;

    use super::*;
    use crate::analysis::CapacityBound;

    fn config(start: u64, end: u64, bins: u64) -> BinnedSpan {
        BinnedSpan::try_new(span(start, end), NonZero::new(bins).unwrap()).unwrap()
    }

    fn span(start: u64, end: u64) -> SpanNanoSec {
        SpanNanoSec::try_new(start, end).unwrap()
    }

    fn capacity(name: &'static str, kind: CapacityKind) -> CapacityDecl {
        CapacityDecl {
            name,
            kind,
            bound: CapacityBound::Unbounded,
        }
    }

    fn value(capacity: &'static str, value: u64) -> CapacityValue {
        CapacityValue { capacity, value }
    }

    #[test]
    fn limits_bin_count() {
        let largest = config(0, 1, MAX_TIMELINE_BINS);
        assert!(ResourceTimelineBuilder::try_new(&[], largest, None).is_ok());
        assert!(ResourceTimelineByKeyBuilder::<&str>::try_new(&[], largest, None).is_ok());

        let oversized = config(0, 1, MAX_TIMELINE_BINS + 1);
        assert!(ResourceTimelineBuilder::try_new(&[], oversized, None).is_err());
        assert!(ResourceTimelineByKeyBuilder::<&str>::try_new(&[], oversized, None).is_err());
    }

    #[test]
    fn unknown_capacity_preserves_earlier_values_only() {
        let capacities = [
            capacity("bytes", CapacityKind::Occupancy),
            capacity("slots", CapacityKind::Occupancy),
        ];
        let config = config(0, 20, 2);
        let failed_id = Uuid::from_u128(1);
        let valid_id = Uuid::from_u128(2);
        let invalid = [value("bytes", 5), value("unknown", 1), value("slots", 7)];
        let mut plain = ResourceTimelineBuilder::try_new(&capacities, config, Some(5)).unwrap();
        let mut keyed =
            ResourceTimelineByKeyBuilder::try_new(&capacities, config, Some(5)).unwrap();

        assert_eq!(
            plain
                .try_push(failed_id, span(0, 10), invalid)
                .unwrap_err()
                .0,
            "unknown"
        );
        assert_eq!(
            keyed
                .try_push("running", failed_id, span(0, 10), invalid)
                .unwrap_err()
                .0,
            "unknown"
        );

        plain
            .try_push(valid_id, span(10, 20), [value("bytes", 2)])
            .unwrap();
        keyed
            .try_push("running", valid_id, span(10, 20), [value("bytes", 2)])
            .unwrap();

        let plain = plain.build();
        assert_eq!(plain.data["bytes"], [5.0, 2.0]);
        assert!(!plain.data.contains_key("slots"));
        assert_eq!(plain.long_entities, [valid_id]);

        let keyed = keyed.build();
        assert_eq!(keyed.data[&("running", "bytes")], [5.0, 2.0]);
        assert!(!keyed.data.contains_key(&("running", "slots")));
        assert_eq!(keyed.long_entities, [valid_id]);
    }

    #[test]
    fn empty_rate_bins_stay_zero() {
        let capacities = [capacity("rate", CapacityKind::Rate)];
        let mut builder =
            ResourceTimelineBuilder::try_new(&capacities, config(0, 100, 2), None).unwrap();

        // Ignoring a zero-duration rate must not create NaNs.
        builder
            .try_push(Uuid::nil(), span(50, 50), [value("rate", 1)])
            .unwrap();
        builder
            .try_push(Uuid::nil(), span(200, 300), [value("rate", 100)])
            .unwrap();

        assert_eq!(builder.build().data["rate"], [0.0, 0.0]);
    }

    #[test]
    fn rate_bins_per_second() {
        const SECOND: u64 = 1_000_000_000;
        const RATE: &str = "bytes";
        const OCCUPANCY: &str = "connections";

        let capacities = [
            capacity(RATE, CapacityKind::Rate),
            capacity(OCCUPANCY, CapacityKind::Occupancy),
        ];
        let config = config(SECOND, 5 * SECOND, 4);
        let mut builder = ResourceTimelineBuilder::try_new(&capacities, config, None).unwrap();
        let mut keyed = ResourceTimelineByKeyBuilder::try_new(&capacities, config, None).unwrap();

        // Clip the first span; split the second across bins and overlap both.
        for (start, end, bytes) in [(0, 3 * SECOND, 300), (SECOND + SECOND / 2, 4 * SECOND, 500)] {
            let id = Uuid::now_v7();
            let values = [value(RATE, bytes), value(OCCUPANCY, 1)];
            builder.try_push(id, span(start, end), values).unwrap();
            keyed
                .try_push("transfer", id, span(start, end), values)
                .unwrap();
        }

        let timeline = builder.build();
        let keyed_timeline = keyed.build();
        assert_eq!(timeline.config, config);
        assert_eq!(keyed_timeline.config, config);

        // 100 bytes/s plus 200 bytes/s weighted by each bin's overlap.
        for (capacity, expected) in [
            (RATE, [200.0, 300.0, 200.0, 0.0]),
            (OCCUPANCY, [1.5, 2.0, 1.0, 0.0]),
        ] {
            assert_eq!(timeline.data[capacity][..], expected);
            assert_eq!(keyed_timeline.data[&("transfer", capacity)][..], expected);
        }
    }

    #[test]
    fn test_resource_timeline_aggregated() {
        let capacities = [capacity("capacity_bytes", CapacityKind::Occupancy)];
        let config = config(0, 1000, 10);
        let mut builder = ResourceTimelineBuilder::try_new(&capacities, config, None).unwrap();

        for i in 0..4 {
            builder
                .try_push(
                    Uuid::now_v7(),
                    span(i * 100, 1000 - i * 100),
                    [value("capacity_bytes", 250)],
                )
                .unwrap();
        }

        let timeline = builder.build();

        // Config shouldn't be modified.
        assert_eq!(timeline.config, config);

        // We should have bin datapoints for the "capacity_bytes" capacity.
        assert!(timeline.data.contains_key("capacity_bytes"));

        let values = timeline.data.get("capacity_bytes").unwrap();

        // Check whether the "trianglish" utilization is correct after aggregation:
        assert_eq!(
            values[..],
            [
                // FSMs using 250 capacity each:
                //  1|   1,2| 1,2,3|1,2,3,4|1,2,3,4|1,2,3,4|1,2,3,4| 1,2,3|   1,2|     1|
                250.0, 500.0, 750.0, 1000.0, 1000.0, 1000.0, 1000.0, 750.0, 500.0, 250.0,
            ],
        );
    }

    #[test]
    fn test_resource_timeline_aggregated_multi_capacity() {
        let capacities = [
            capacity("a", CapacityKind::Occupancy),
            capacity("b", CapacityKind::Occupancy),
        ];
        let config = config(0, 1000, 10);
        let mut builder = ResourceTimelineBuilder::try_new(&capacities, config, None).unwrap();

        for i in 0..2 {
            builder
                .try_push(
                    Uuid::now_v7(),
                    span(i * 250, 1000 - i * 250),
                    [value("a", 250), value("b", 1)],
                )
                .unwrap();
        }

        let timeline = builder.build();

        assert_eq!(timeline.config, config);
        assert!(timeline.data.contains_key("a"));
        assert!(timeline.data.contains_key("b"));

        let a = timeline.data.get("a").unwrap();
        let b = timeline.data.get("b").unwrap();

        assert_eq!(
            a[..],
            [
                // 3 FSMs increasing 250 of "a" at intervals of 250.
                // Bin start - end -> Util FSM 1 + Util FSM 2 + Util FSM 3
                // 000 - 100 -> 250
                // 100 - 200 -> ...
                // 200 - 300 -> 250 + (300 - 250) / 100 * 250 = 375
                // 300 - 400 -> 250 + (400 - 300) / 100 * 250 = 500
                // 400 - 500 -> ...
                // 500 - 600 -> ...
                // 600 - 700 -> ...
                // 700 - 800 -> 250 + (800 - 750) / 100 * 250 = 375
                // 800 - 900 -> 250
                // 900- 1000 -> ...
                250.0, 250.0, 375.0, 500.0, 500.0, 500.0, 500.0, 375.0, 250.0, 250.0
            ],
        );
        assert_eq!(b[..], [1.0, 1.0, 1.5, 2.0, 2.0, 2.0, 2.0, 1.5, 1.0, 1.0],);
    }

    #[test]
    fn test_resource_timeline_aggregated_multi_state() {
        let capacities = [capacity("capacity_bytes", CapacityKind::Occupancy)];
        let config = config(0, 1000, 10);
        let mut builder = ResourceTimelineByKeyBuilder::try_new(&capacities, config, None).unwrap();

        for i in 0..4 {
            let id = Uuid::now_v7();
            builder
                .try_push(
                    "state_a",
                    id,
                    span(i * 100, 500),
                    [value("capacity_bytes", 250)],
                )
                .unwrap();
            builder
                .try_push(
                    "state_b",
                    id,
                    span(500, 1000 - i * 100),
                    [value("capacity_bytes", 42)],
                )
                .unwrap();
        }

        let timeline = builder.build();

        // Config shouldn't be modified.
        assert_eq!(timeline.config, config);

        // For each capacity, we should have values per state

        let state_a_bytes = timeline.data.get(&("state_a", "capacity_bytes")).unwrap();
        let state_b_bytes = timeline.data.get(&("state_b", "capacity_bytes")).unwrap();

        // Check whether the "trianglish" utilization is correct after aggregation:
        assert_eq!(
            state_a_bytes[..],
            [
                // all four "a" states ramp up with 250 steps and end halfway the entire timeline
                1.0 * 250.0,
                2.0 * 250.0,
                3.0 * 250.0,
                4.0 * 250.0,
                4.0 * 250.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0
            ],
        );
        assert_eq!(
            state_b_bytes[..],
            // all four "b" states start with 42 util halfway the tlime and then ramp down
            [
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                42.0 * 4.0,
                42.0 * 4.0,
                42.0 * 3.0,
                42.0 * 2.0,
                42.0 * 1.0,
            ],
        );
    }

    /// Don't include long entities outside the window.
    #[test]
    fn test_long_entities_outside_window_excluded() {
        let capacities = [capacity("capacity_bytes", CapacityKind::Occupancy)];
        let config = config(1000, 2000, 10);
        let mut builder = ResourceTimelineBuilder::try_new(&capacities, config, Some(100)).unwrap();
        let outside = Uuid::now_v7();
        let inside = Uuid::now_v7();
        for (id, start, end) in [
            (outside, 0, 500),
            (outside, 2500, 3000),
            (inside, 500, 1500),
            (inside, 1100, 1900),
        ] {
            builder
                .try_push(id, span(start, end), [value("capacity_bytes", 1)])
                .unwrap();
        }
        assert_eq!(builder.build().long_entities, [inside]);
    }
}
