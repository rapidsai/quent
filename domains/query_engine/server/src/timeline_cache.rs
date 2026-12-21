// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    sync::Arc,
    time::Duration,
};

use moka::future::Cache;
use quent_query_engine_analyzer::ui::UiTimelineAnalyzer;
use quent_query_engine_ui::{OperatorFilter, QueryFilter};
use quent_resource::analysis::MAX_TIMELINE_BINS;
use quent_time::{SpanNanoSec, TimeNanoSec, bin::BinnedSpan, to_nanosecs, to_secs};
use quent_ui::timeline::{
    request::{
        BulkChunkedTimelineRequest, BulkTimelineRequest, SingleTimelineRequest, TimelineConfig,
        TimelineRequest,
    },
    response::{
        BulkTimelinesResponse, BulkTimelinesResponseEntry, ResourceTimeline,
        ResourceTimelineBinned, ResourceTimelineBinnedByState, SingleTimelineResponse,
    },
};
use tracing::{debug, trace};
use uuid::Uuid;

use crate::error::{ServerError, ServerResult};

/// Target number of chunks visible in the current view range.
const TARGET_CHUNKS_PER_VIEW: u64 = 2;

/// Newtype wrapper for `f64` that provides `Hash` and `Eq` via bit representation.
/// Two floats are considered equal when their bits are identical (NaN == NaN).
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct HashableF64(u64);

impl From<f64> for HashableF64 {
    fn from(v: f64) -> Self {
        Self(v.to_bits())
    }
}

/// View of a timeline entry's identity fields, excluding viewport config.
///
/// The viewport config (`start`, `end`, `num_bins`) is intentionally omitted:
/// `start`/`end` vary with every pan or zoom, and `num_bins` is already a
/// separate field in `ChunkCacheKey`. Only the query-identity fields determine
/// whether two requests map to the same cached chunks.
#[derive(Hash, PartialEq, Eq)]
enum EntryParamsKey<'a> {
    Resource {
        resource_id: Uuid,
        long_entities_threshold_s: Option<HashableF64>,
        entity_type_name: Option<&'a str>,
        operator_ids: Vec<Uuid>,
    },
    ResourceGroup {
        resource_group_id: Uuid,
        resource_type_name: &'a str,
        long_entities_threshold_s: Option<HashableF64>,
        entity_type_name: Option<&'a str>,
        operator_ids: Vec<Uuid>,
    },
}

impl<'a> EntryParamsKey<'a> {
    fn from_request(entry: &'a TimelineRequest<OperatorFilter>) -> Self {
        match entry {
            TimelineRequest::Resource(r) => Self::Resource {
                resource_id: r.resource_id,
                long_entities_threshold_s: r.long_entities_threshold_s.map(HashableF64::from),
                entity_type_name: r.entity_filter.entity_type_name.as_deref(),
                operator_ids: canonical_operator_ids(&r.application),
            },
            TimelineRequest::ResourceGroup(rg) => Self::ResourceGroup {
                resource_group_id: rg.resource_group_id,
                resource_type_name: &rg.resource_type_name,
                long_entities_threshold_s: rg.long_entities_threshold_s.map(HashableF64::from),
                entity_type_name: rg.entity_filter.entity_type_name.as_deref(),
                operator_ids: canonical_operator_ids(&rg.app_params),
            },
        }
    }
}

fn canonical_operator_ids(filter: &OperatorFilter) -> Vec<Uuid> {
    let mut operator_ids = filter.operator_ids.clone();
    operator_ids.sort_unstable();
    operator_ids.dedup();
    operator_ids
}

/// Pairs an entry key with global app params for stable cache key hashing.
#[derive(Hash, PartialEq, Eq)]
struct CacheParamsKey<'a, AppParams> {
    entry: EntryParamsKey<'a>,
    app_params: &'a AppParams,
}

/// Chunks share a bin width and start on bin boundaries relative to the query.
struct ChunkGeometry {
    view: SpanNanoSec,
    model_duration: TimeNanoSec,
    zoom_level: u64,
    bin_duration: TimeNanoSec,
    total_bins: u64,
    first_chunk: u64,
    last_chunk: u64,
    num_bins: u16,
}

impl ChunkGeometry {
    fn new(model_duration: TimeNanoSec, config: &TimelineConfig) -> Option<Self> {
        let view = SpanNanoSec::try_new(to_nanosecs(config.start), to_nanosecs(config.end)).ok()?;
        if view.duration() == 0 || view.start() >= model_duration {
            return None;
        }

        // Rounding each chunk's bins up independently would overlap the next chunk.
        // Each bin needs at least one nanosecond, even at the highest zoom level.
        let zoom_level = determine_zoom_level(view.duration(), model_duration);
        let target_duration = model_duration / zoom_level;
        let num_bins = u64::from(config.num_bins).min(target_duration);
        let bin_duration = target_duration.checked_div(num_bins)?;
        let chunk_duration = bin_duration * num_bins;

        Some(Self {
            view,
            model_duration,
            zoom_level,
            bin_duration,
            total_bins: model_duration.div_ceil(bin_duration),
            first_chunk: view.start() / chunk_duration,
            last_chunk: (view.end().min(model_duration) - 1) / chunk_duration,
            num_bins: num_bins as u16,
        })
    }

    fn cache_key(&self, engine_id: Uuid, params_hash: u64, chunk_idx: u64) -> ChunkCacheKey {
        ChunkCacheKey {
            engine_id,
            params_hash,
            model_duration: self.model_duration,
            zoom_level: self.zoom_level,
            chunk_idx,
            num_bins: self.num_bins,
        }
    }

    fn config(&self, chunk_idx: u64) -> TimelineConfig {
        let first_bin = chunk_idx * u64::from(self.num_bins);
        // The last chunk may need fewer bins to cover the remaining time.
        let num_bins = u64::from(self.num_bins).min(self.total_bins - first_bin);
        TimelineConfig {
            num_bins: num_bins as u16,
            start: to_secs(first_bin * self.bin_duration),
            end: to_secs((first_bin + num_bins).saturating_mul(self.bin_duration)),
        }
    }
}

/// Result of a bulk cache check: which chunks were hits and which were misses.
struct CacheCheckResult {
    /// Cached chunk responses accumulated per entry key.
    entry_chunks: HashMap<String, Vec<SingleTimelineResponse>>,
    /// Entry keys that missed, grouped by chunk index.
    chunk_misses: HashMap<u64, Vec<String>>,
    hit_count: u64,
    miss_count: u64,
}

/// Identity of a cache lookup: engine, per-entry param hashes, and chunk geometry.
/// Together these uniquely determine the `ChunkCacheKey` for every (entry, chunk) pair.
struct CacheRequestContext<'a> {
    engine_id: Uuid,
    entry_hashes: &'a HashMap<String, u64>,
    geometry: &'a ChunkGeometry,
}

/// Key identifying a cached timeline chunk.
#[derive(Clone, Debug, Hash, Eq, PartialEq)]
struct ChunkCacheKey {
    engine_id: Uuid,
    params_hash: u64,
    // A longer recording can change the bin width at the same zoom level.
    model_duration: TimeNanoSec,
    zoom_level: u64,
    chunk_idx: u64,
    num_bins: u16,
}

/// Cache for timeline chunk responses.
///
/// Used by both single and bulk timeline endpoints. The same `ChunkCacheKey`
/// structure works for both: the `params_hash` is computed per-entry, so
/// an entry fetched via bulk produces the same cache key as if it were
/// fetched via single (allowing cross-endpoint cache sharing).
#[derive(Clone)]
pub struct TimelineCache {
    chunks: Cache<ChunkCacheKey, SingleTimelineResponse>,
}

impl TimelineCache {
    pub(crate) fn new() -> Self {
        Self {
            chunks: Cache::builder()
                .max_capacity(4096)
                .time_to_live(Duration::from_hours(1))
                .build(),
        }
    }

    /// Fetch bulk timelines, serving as many chunks from cache as possible.
    pub(crate) async fn cached_bulk_timeline<A>(
        &self,
        analyzer: Arc<A>,
        engine_id: Uuid,
        model_duration: TimeNanoSec,
        request: BulkTimelineRequest<QueryFilter, OperatorFilter>,
    ) -> ServerResult<BulkTimelinesResponse>
    where
        A: UiTimelineAnalyzer + Send + Sync + 'static,
    {
        for entry in request.entries.values() {
            validate_bin_count(entry.config().num_bins)?;
        }
        let Some(geometry) = compute_chunk_geometry(model_duration, &request) else {
            return Ok(tokio::task::spawn_blocking(move || {
                analyzer.bulk_resource_timeline(request)
            })
            .await??);
        };

        let entry_hashes = compute_entry_hashes(&request.entries, &request.app_params);
        let ctx = CacheRequestContext {
            engine_id,
            entry_hashes: &entry_hashes,
            geometry: &geometry,
        };
        let cache_result = self.check_cache(&ctx).await;

        debug!(
            hit_count = cache_result.hit_count,
            miss_count = cache_result.miss_count,
            zoom_level = geometry.zoom_level,
            n_entries = request.entries.len(),
            "bulk timeline cache check"
        );

        let CacheCheckResult {
            mut entry_chunks,
            chunk_misses,
            ..
        } = cache_result;

        if !chunk_misses.is_empty() {
            let mut error_entries = HashMap::new();
            self.fetch_missing_chunks(
                Arc::clone(&analyzer),
                &request,
                &chunk_misses,
                &ctx,
                &mut entry_chunks,
                &mut error_entries,
            )
            .await?;

            let mut response = assemble_bulk_response(entry_chunks, geometry.view)?;
            response.entries.extend(error_entries);
            return Ok(response);
        }

        assemble_bulk_response(entry_chunks, geometry.view)
    }

    /// Check the cache for each (entry, chunk) pair in the current viewport.
    async fn check_cache(&self, ctx: &CacheRequestContext<'_>) -> CacheCheckResult {
        let mut entry_chunks: HashMap<String, Vec<SingleTimelineResponse>> = HashMap::new();
        let mut chunk_misses: HashMap<u64, Vec<String>> = HashMap::new();
        let mut hit_count = 0u64;
        let mut miss_count = 0u64;

        for chunk_idx in ctx.geometry.first_chunk..=ctx.geometry.last_chunk {
            for (key, &params_hash) in ctx.entry_hashes {
                let cache_key = ctx
                    .geometry
                    .cache_key(ctx.engine_id, params_hash, chunk_idx);

                if let Some(cached) = self.chunks.get(&cache_key).await {
                    hit_count += 1;
                    entry_chunks.entry(key.clone()).or_default().push(cached);
                } else {
                    miss_count += 1;
                    chunk_misses.entry(chunk_idx).or_default().push(key.clone());
                }
            }
        }

        CacheCheckResult {
            entry_chunks,
            chunk_misses,
            hit_count,
            miss_count,
        }
    }

    /// Fetch every (entry, chunk) pair flagged as a miss, in a single chunked
    /// analyzer call. Caches the canonical chunks and accumulates per-entry
    /// chunk responses; per-entry errors land in `error_entries`.
    async fn fetch_missing_chunks<A>(
        &self,
        analyzer: Arc<A>,
        request: &BulkTimelineRequest<QueryFilter, OperatorFilter>,
        chunk_misses: &HashMap<u64, Vec<String>>,
        ctx: &CacheRequestContext<'_>,
        entry_chunks: &mut HashMap<String, Vec<SingleTimelineResponse>>,
        error_entries: &mut HashMap<String, BulkTimelinesResponseEntry>,
    ) -> ServerResult<()>
    where
        A: UiTimelineAnalyzer + Send + Sync + 'static,
    {
        // Union of missed chunk indices, sorted for stable response slot ordering.
        let mut miss_chunk_indices: Vec<u64> = chunk_misses.keys().copied().collect();
        miss_chunk_indices.sort();
        if miss_chunk_indices.is_empty() {
            return Ok(());
        }

        // For each entry that missed at least one chunk, the set of chunk indices
        // it missed. Used to discard responses for pairs the analyzer recomputed
        // redundantly when entries have non-uniform miss patterns (rare).
        let mut entry_miss_chunks: HashMap<String, std::collections::HashSet<u64>> = HashMap::new();
        for (chunk_idx, keys) in chunk_misses {
            for k in keys {
                entry_miss_chunks
                    .entry(k.clone())
                    .or_default()
                    .insert(*chunk_idx);
            }
        }

        let mut miss_entry_keys: std::collections::HashSet<String> =
            std::collections::HashSet::new();
        for keys in chunk_misses.values() {
            for k in keys {
                miss_entry_keys.insert(k.clone());
            }
        }

        debug!(
            n_miss_chunks = miss_chunk_indices.len(),
            n_miss_entries = miss_entry_keys.len(),
            zoom_level = ctx.geometry.zoom_level,
            "bulk timeline: fetching missing chunks"
        );

        let configs: Vec<TimelineConfig> = miss_chunk_indices
            .iter()
            .map(|&chunk_idx| ctx.geometry.config(chunk_idx))
            .collect();

        let chunked_entries: HashMap<String, TimelineRequest<OperatorFilter>> = miss_entry_keys
            .into_iter()
            .map(|k| {
                let request = request.entries[&k].clone();
                (k, request)
            })
            .collect();

        let a = Arc::clone(&analyzer);
        let app_params_clone = request.app_params.clone();
        let response = tokio::task::spawn_blocking(move || {
            a.bulk_chunked_resource_timeline(BulkChunkedTimelineRequest {
                entries: chunked_entries,
                configs,
                app_params: app_params_clone,
            })
        })
        .await??;

        for (key, per_chunk) in response.entries {
            if per_chunk.len() != miss_chunk_indices.len() {
                return Err(ServerError::Cache(format!(
                    "chunked analyzer returned {} slots for entry '{}', expected {}",
                    per_chunk.len(),
                    key,
                    miss_chunk_indices.len()
                )));
            }
            // Skip entries the analyzer recomputed redundantly (mixed miss
            // patterns, rare). We only cache and collect slots that we actually
            // asked for.
            let Some(missed_chunks) = entry_miss_chunks.get(&key) else {
                continue;
            };
            for (slot_idx, entry_resp) in per_chunk.into_iter().enumerate() {
                let chunk_idx = miss_chunk_indices[slot_idx];
                if !missed_chunks.contains(&chunk_idx) {
                    continue;
                }
                match entry_resp {
                    BulkTimelinesResponseEntry::Ok { config, data, .. } => {
                        let single = SingleTimelineResponse { config, data };
                        let cache_key = ctx.geometry.cache_key(
                            ctx.engine_id,
                            ctx.entry_hashes[&key],
                            chunk_idx,
                        );
                        self.chunks.insert(cache_key, single.clone()).await;
                        entry_chunks.entry(key.clone()).or_default().push(single);
                    }
                    BulkTimelinesResponseEntry::Error { message } => {
                        error_entries
                            .insert(key.clone(), BulkTimelinesResponseEntry::Error { message });
                    }
                }
            }
        }

        Ok(())
    }

    pub(crate) async fn cached_single_timeline<A>(
        &self,
        analyzer: Arc<A>,
        engine_id: Uuid,
        model_duration: TimeNanoSec,
        request: SingleTimelineRequest<QueryFilter, OperatorFilter>,
    ) -> ServerResult<SingleTimelineResponse>
    where
        A: UiTimelineAnalyzer + Send + Sync + 'static,
    {
        validate_bin_count(request.entry.config().num_bins)?;
        let Some(geometry) = ChunkGeometry::new(model_duration, request.entry.config()) else {
            return Ok(analyzer.single_resource_timeline(request)?);
        };

        // Hash the entry + app_params for cache key construction.
        // Strip the viewport config before hashing — same reasoning as in cached_bulk_timeline.
        let params_hash = {
            let cache_key = CacheParamsKey {
                entry: EntryParamsKey::from_request(&request.entry),
                app_params: &request.app_params,
            };
            let mut hasher = DefaultHasher::new();
            cache_key.hash(&mut hasher);
            hasher.finish()
        };

        let mut chunk_responses: Vec<SingleTimelineResponse> = Vec::new();
        for chunk_idx in geometry.first_chunk..=geometry.last_chunk {
            let cache_key = geometry.cache_key(engine_id, params_hash, chunk_idx);

            if let Some(cached) = self.chunks.get(&cache_key).await {
                trace!("timeline chunk cache hit: {cache_key:?}");
                chunk_responses.push(cached);
                continue;
            }

            trace!("timeline chunk cache miss: {cache_key:?}");

            let chunk_request = SingleTimelineRequest {
                entry: request
                    .entry
                    .clone()
                    .with_config(geometry.config(chunk_idx)),
                app_params: request.app_params.clone(),
            };

            let a = Arc::clone(&analyzer);
            let response =
                tokio::task::spawn_blocking(move || a.single_resource_timeline(chunk_request))
                    .await??;
            self.chunks.insert(cache_key, response.clone()).await;
            chunk_responses.push(response);
        }

        let req_span = geometry.view;
        if chunk_responses.len() == 1 {
            let chunk = chunk_responses.into_iter().next().unwrap();
            let chunk_start_ns = to_nanosecs(chunk.config.span.start());
            let chunk_end_ns = to_nanosecs(chunk.config.span.end());
            if chunk_start_ns == req_span.start() && chunk_end_ns == req_span.end() {
                return Ok(chunk);
            }
            return combine_chunks(&[chunk], req_span);
        }

        combine_chunks(&chunk_responses, req_span)
    }
}

fn validate_bin_count(num_bins: u16) -> ServerResult<()> {
    if u64::from(num_bins) > MAX_TIMELINE_BINS {
        return Err(ServerError::TooManyTimelineBins(num_bins));
    }
    Ok(())
}

fn determine_zoom_level(view_duration: TimeNanoSec, total_duration: TimeNanoSec) -> u64 {
    if view_duration == 0 {
        return 1;
    }
    (total_duration.saturating_mul(TARGET_CHUNKS_PER_VIEW) / view_duration)
        .clamp(1, total_duration.max(1))
}

/// Computes chunk geometry from the model duration and the current viewport.
///
/// Returns `None` for empty or invalid windows and when entries need different
/// windows or bin counts. These requests bypass the cache.
fn compute_chunk_geometry(
    model_duration: TimeNanoSec,
    request: &BulkTimelineRequest<QueryFilter, OperatorFilter>,
) -> Option<ChunkGeometry> {
    let mut configs = request.entries.values().map(|entry| entry.config());
    let timeline_config = configs.next()?;
    if configs.any(|config| {
        config.start != timeline_config.start
            || config.end != timeline_config.end
            || config.num_bins != timeline_config.num_bins
    }) {
        return None;
    }

    ChunkGeometry::new(model_duration, timeline_config)
}

/// Hash each entry's identity fields (excluding viewport config) into a stable `u64`.
fn compute_entry_hashes<GP>(
    entries: &HashMap<String, TimelineRequest<OperatorFilter>>,
    app_params: &GP,
) -> HashMap<String, u64>
where
    GP: Hash,
{
    entries
        .iter()
        .map(|(key, entry)| {
            let cache_key = CacheParamsKey {
                entry: EntryParamsKey::from_request(entry),
                app_params,
            };
            let mut hasher = DefaultHasher::new();
            cache_key.hash(&mut hasher);
            (key.clone(), hasher.finish())
        })
        .collect()
}

/// Assemble the final bulk response from the accumulated per-entry chunk slices.
fn assemble_bulk_response(
    entry_chunks: HashMap<String, Vec<SingleTimelineResponse>>,
    view: SpanNanoSec,
) -> ServerResult<BulkTimelinesResponse> {
    let mut result_entries: HashMap<String, BulkTimelinesResponseEntry> = HashMap::new();

    for (key, chunks) in &entry_chunks {
        if chunks.is_empty() {
            continue;
        }

        let combined = combine_chunks(chunks, view)?;
        result_entries.insert(
            key.clone(),
            BulkTimelinesResponseEntry::Ok {
                message: String::new(),
                config: combined.config,
                data: combined.data,
            },
        );
    }

    Ok(BulkTimelinesResponse {
        entries: result_entries,
    })
}

fn combine_chunks(
    chunks: &[SingleTimelineResponse],
    req_span: SpanNanoSec,
) -> ServerResult<SingleTimelineResponse> {
    let mut sorted: Vec<&SingleTimelineResponse> = chunks.iter().collect();
    sorted.sort_by(|a, b| {
        a.config
            .span
            .start()
            .partial_cmp(&b.config.span.start())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let is_binned_by_state = matches!(&sorted[0].data, ResourceTimeline::BinnedByState(_));

    // Collect long_fsms from all chunks, deduplicated by ID.
    let mut seen_fsm_ids = std::collections::HashSet::new();
    let mut long_fsms = Vec::new();
    for chunk in &sorted {
        let chunk_fsms = match &chunk.data {
            ResourceTimeline::Binned(data) => &data.long_fsms,
            ResourceTimeline::BinnedByState(data) => &data.long_fsms,
        };
        for fsm in chunk_fsms {
            if seen_fsm_ids.insert(fsm.id) {
                long_fsms.push(fsm.clone());
            }
        }
    }

    // Chunks can omit inactive series. Fill gaps before appending the next
    // values, then pad each series to the full length after the last chunk.
    if is_binned_by_state {
        let mut combined: std::collections::HashMap<
            String,
            std::collections::HashMap<String, Vec<f64>>,
        > = std::collections::HashMap::new();
        let mut total_bins: u64 = 0;
        let mut combined_start: Option<TimeNanoSec> = None;
        let mut combined_end: Option<TimeNanoSec> = None;

        for chunk in &sorted {
            let (start_idx, end_idx) = overlap_indices(chunk, &req_span);
            if start_idx >= end_idx {
                continue;
            }
            let (bin_start, bin_end) = selected_bin_span(chunk, start_idx, end_idx);
            combined_start.get_or_insert(bin_start);
            combined_end = Some(bin_end);

            if let ResourceTimeline::BinnedByState(ref data) = chunk.data {
                for (cap_name, states) in &data.capacities_states_values {
                    let cap_entry = combined.entry(cap_name.clone()).or_default();
                    for (state_name, values) in states {
                        let series = cap_entry.entry(state_name.clone()).or_default();
                        series.resize(total_bins as usize, 0.0);
                        series.extend_from_slice(&values[start_idx..end_idx]);
                    }
                }
            }
            total_bins += (end_idx - start_idx) as u64;
        }
        for series in combined.values_mut().flat_map(|states| states.values_mut()) {
            series.resize(total_bins as usize, 0.0);
        }

        let combined_span = SpanNanoSec::try_new(
            combined_start.unwrap_or(req_span.start()),
            combined_end.unwrap_or(req_span.end()),
        )?;
        let config = BinnedSpan::try_new(
            combined_span,
            std::num::NonZero::try_from(total_bins).map_err(|e| {
                quent_time::TimeError::InvalidArgument(format!("combined bins must be > 0: {e}"))
            })?,
        )?
        .try_to_secs_relative(0)?;

        Ok(SingleTimelineResponse {
            config,
            data: ResourceTimeline::BinnedByState(ResourceTimelineBinnedByState {
                config,
                capacities_states_values: combined,
                long_fsms,
            }),
        })
    } else {
        let mut combined: std::collections::HashMap<String, Vec<f64>> =
            std::collections::HashMap::new();
        let mut total_bins: u64 = 0;
        let mut combined_start: Option<TimeNanoSec> = None;
        let mut combined_end: Option<TimeNanoSec> = None;

        for chunk in &sorted {
            let (start_idx, end_idx) = overlap_indices(chunk, &req_span);
            if start_idx >= end_idx {
                continue;
            }
            let (bin_start, bin_end) = selected_bin_span(chunk, start_idx, end_idx);
            combined_start.get_or_insert(bin_start);
            combined_end = Some(bin_end);

            if let ResourceTimeline::Binned(ref data) = chunk.data {
                for (cap_name, values) in &data.capacities_values {
                    let series = combined.entry(cap_name.clone()).or_default();
                    series.resize(total_bins as usize, 0.0);
                    series.extend_from_slice(&values[start_idx..end_idx]);
                }
            }
            total_bins += (end_idx - start_idx) as u64;
        }
        for series in combined.values_mut() {
            series.resize(total_bins as usize, 0.0);
        }

        let combined_span = SpanNanoSec::try_new(
            combined_start.unwrap_or(req_span.start()),
            combined_end.unwrap_or(req_span.end()),
        )?;
        let config = BinnedSpan::try_new(
            combined_span,
            std::num::NonZero::try_from(total_bins).map_err(|e| {
                quent_time::TimeError::InvalidArgument(format!("combined bins must be > 0: {e}"))
            })?,
        )?
        .try_to_secs_relative(0)?;

        Ok(SingleTimelineResponse {
            config,
            data: ResourceTimeline::Binned(ResourceTimelineBinned {
                config,
                capacities_values: combined,
                long_fsms,
            }),
        })
    }
}

fn selected_bin_span(
    chunk: &SingleTimelineResponse,
    start_idx: usize,
    end_idx: usize,
) -> (TimeNanoSec, TimeNanoSec) {
    let chunk_start = to_nanosecs(chunk.config.span.start());
    let bin_duration_ns = to_nanosecs(chunk.config.bin_duration);
    (
        chunk_start + (start_idx as u64 * bin_duration_ns),
        chunk_start + (end_idx as u64 * bin_duration_ns),
    )
}

fn overlap_indices(chunk: &SingleTimelineResponse, req_span: &SpanNanoSec) -> (usize, usize) {
    let chunk_start = to_nanosecs(chunk.config.span.start());
    let chunk_end = to_nanosecs(chunk.config.span.end());
    let bin_duration_ns = to_nanosecs(chunk.config.bin_duration);
    let num_bins = chunk.config.num_bins as usize;

    let chunk_span = match SpanNanoSec::try_new(chunk_start, chunk_end) {
        Ok(s) => s,
        Err(_) => return (0, 0),
    };

    if !chunk_span.intersects(req_span) || bin_duration_ns == 0 {
        return (0, 0);
    }

    let overlap_start = req_span.start().max(chunk_start);
    let overlap_end = req_span.end().min(chunk_end);

    let start_idx = ((overlap_start - chunk_start) / bin_duration_ns) as usize;
    let end_idx = (overlap_end - chunk_start).div_ceil(bin_duration_ns) as usize;

    (start_idx.min(num_bins), end_idx.min(num_bins))
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex},
    };

    use axum::http::StatusCode;
    use quent_query_engine_analyzer::Result as QueryEngineResult;
    use quent_ui::{
        fsm::{FiniteStateMachine, FsmTransition},
        timeline::{
            request::{
                BulkTimelineRequest, EntityFilter, ResourceTimelineRequest, SingleTimelineRequest,
                TimelineConfig, TimelineRequest,
            },
            response::{
                BulkTimelinesResponse, BulkTimelinesResponseEntry, ResourceTimeline,
                ResourceTimelineBinned, SingleTimelineResponse,
            },
        },
    };
    use uuid::Uuid;

    use super::*;

    const MODEL_DURATION: TimeNanoSec = 100_000_000_000;

    #[derive(Clone, Debug, PartialEq)]
    struct BulkCallEntry {
        key: String,
        start: f64,
        end: f64,
        operator_ids: Vec<Uuid>,
    }

    struct TestAnalyzer {
        engine_id: Uuid,
        calls: Mutex<Vec<Vec<BulkCallEntry>>>,
        // Per-entry series offset, keyed by entry key (missing key defaults to
        // 0). Distinguishes each entry's output series and, via the sentinel
        // 999, triggers an error entry. Carries the per-entry test variation
        // that the fixed `OperatorFilter` contract no longer lets a request
        // supply.
        series_offsets: HashMap<String, u32>,
    }

    impl TestAnalyzer {
        fn new() -> Self {
            Self::with_series_offsets(HashMap::new())
        }

        fn with_series_offsets(series_offsets: HashMap<String, u32>) -> Self {
            let engine_id = Uuid::from_u128(1);
            Self {
                engine_id,
                calls: Mutex::new(Vec::new()),
                series_offsets,
            }
        }

        fn series_offset(&self, key: &str) -> u32 {
            self.series_offsets.get(key).copied().unwrap_or(0)
        }

        fn call_entries(&self) -> Vec<BulkCallEntry> {
            let mut entries = self
                .calls
                .lock()
                .unwrap()
                .iter()
                .flat_map(|call| call.iter().cloned())
                .collect::<Vec<_>>();
            entries.sort_by(|a, b| {
                a.start
                    .partial_cmp(&b.start)
                    .unwrap()
                    .then_with(|| a.key.cmp(&b.key))
            });
            entries
        }

        fn call_keys_by_call(&self) -> Vec<Vec<String>> {
            self.calls
                .lock()
                .unwrap()
                .iter()
                .map(|call| {
                    let mut keys = call
                        .iter()
                        .map(|entry| entry.key.clone())
                        .collect::<Vec<_>>();
                    keys.sort();
                    keys
                })
                .collect()
        }
    }

    impl UiTimelineAnalyzer for TestAnalyzer {
        fn single_resource_timeline(
            &self,
            request: SingleTimelineRequest<QueryFilter, OperatorFilter>,
        ) -> QueryEngineResult<SingleTimelineResponse> {
            match response_entry("single".to_string(), request.entry, 0)?.1 {
                BulkTimelinesResponseEntry::Ok { config, data, .. } => {
                    Ok(SingleTimelineResponse { config, data })
                }
                BulkTimelinesResponseEntry::Error { message } => {
                    unreachable!("unexpected test timeline error: {message}")
                }
            }
        }

        fn bulk_resource_timeline(
            &self,
            request: BulkTimelineRequest<QueryFilter, OperatorFilter>,
        ) -> QueryEngineResult<BulkTimelinesResponse> {
            let mut call = request
                .entries
                .iter()
                .map(|(key, entry)| BulkCallEntry {
                    key: key.clone(),
                    start: entry.config().start,
                    end: entry.config().end,
                    operator_ids: entry_params(entry).operator_ids.clone(),
                })
                .collect::<Vec<_>>();
            call.sort_by(|a, b| a.key.cmp(&b.key));
            self.calls.lock().unwrap().push(call);

            let entries = request
                .entries
                .into_iter()
                .map(|(key, entry)| {
                    let series_offset = self.series_offset(&key);
                    response_entry(key, entry, series_offset)
                })
                .collect::<QueryEngineResult<HashMap<_, _>>>()?;

            Ok(BulkTimelinesResponse { entries })
        }
    }

    fn entry_params(entry: &TimelineRequest<OperatorFilter>) -> &OperatorFilter {
        match entry {
            TimelineRequest::Resource(req) => &req.application,
            TimelineRequest::ResourceGroup(req) => &req.app_params,
        }
    }

    fn response_entry(
        key: String,
        entry: TimelineRequest<OperatorFilter>,
        series_offset: u32,
    ) -> QueryEngineResult<(String, BulkTimelinesResponseEntry)> {
        if series_offset == 999 {
            return Ok((
                key,
                BulkTimelinesResponseEntry::Error {
                    message: "bad entry".to_string(),
                },
            ));
        }

        let params = entry_params(&entry);
        let config = entry.config().try_into_binned_span(0)?;
        let config_secs = config.try_to_secs_relative(0)?;
        let values = (0..config.num_bins.get())
            .map(|idx| {
                let bin = config.bin(idx).unwrap();
                to_secs(bin.start()) + series_offset as f64
            })
            .collect::<Vec<_>>();
        let long_fsms = params
            .operator_ids
            .iter()
            .map(|&id| FiniteStateMachine {
                id,
                type_name: "task".to_string(),
                instance_name: format!("operator-{id}"),
                transitions: vec![
                    FsmTransition {
                        name: "start".to_string(),
                        usages: vec![],
                        timestamp: config_secs.span.start(),
                        attributes: vec![],
                        derived_attributes: vec![],
                    },
                    FsmTransition {
                        name: "end".to_string(),
                        usages: vec![],
                        timestamp: config_secs.span.end(),
                        attributes: vec![],
                        derived_attributes: vec![],
                    },
                ],
            })
            .collect();
        let data = ResourceTimeline::Binned(ResourceTimelineBinned {
            config: config_secs,
            capacities_values: HashMap::from([("capacity".to_string(), values)]),
            long_fsms,
        });

        Ok((
            key,
            BulkTimelinesResponseEntry::Ok {
                message: String::new(),
                config: config_secs,
                data,
            },
        ))
    }

    // Distinct resource id per entry key, so entries sharing an `OperatorFilter`
    // still hash to distinct chunk cache keys (the per-entry separation the old
    // test params provided). Equal keys map to equal ids, so repeated requests
    // for the same entry reuse its cached chunks.
    fn resource_id_for(key: &str) -> Uuid {
        Uuid::from_u128(key.bytes().fold(0u128, |acc, b| (acc << 8) | b as u128))
    }

    fn request(
        entries: Vec<(&str, f64, f64, Option<Uuid>)>,
    ) -> BulkTimelineRequest<QueryFilter, OperatorFilter> {
        request_with_operator_ids(
            entries
                .into_iter()
                .map(|(key, start, end, operator_id)| {
                    (key, start, end, operator_id.into_iter().collect())
                })
                .collect(),
        )
    }

    fn request_with_operator_ids(
        entries: Vec<(&str, f64, f64, Vec<Uuid>)>,
    ) -> BulkTimelineRequest<QueryFilter, OperatorFilter> {
        BulkTimelineRequest {
            entries: entries
                .into_iter()
                .map(|(key, start, end, operator_ids)| {
                    (
                        key.to_string(),
                        TimelineRequest::Resource(ResourceTimelineRequest {
                            resource_id: resource_id_for(key),
                            long_entities_threshold_s: Some(0.0),
                            entity_filter: EntityFilter {
                                entity_type_name: None,
                            },
                            application: OperatorFilter { operator_ids },
                            config: TimelineConfig {
                                num_bins: 4,
                                start,
                                end,
                            },
                        }),
                    )
                })
                .collect(),
            app_params: QueryFilter {
                query_id: Uuid::from_u128(3),
            },
        }
    }

    fn single_request(start: f64, end: f64) -> SingleTimelineRequest<QueryFilter, OperatorFilter> {
        SingleTimelineRequest {
            entry: TimelineRequest::Resource(ResourceTimelineRequest {
                resource_id: resource_id_for("single"),
                long_entities_threshold_s: Some(0.0),
                entity_filter: EntityFilter {
                    entity_type_name: None,
                },
                application: OperatorFilter {
                    operator_ids: Vec::new(),
                },
                config: TimelineConfig {
                    num_bins: 4,
                    start,
                    end,
                },
            }),
            app_params: QueryFilter {
                query_id: Uuid::from_u128(3),
            },
        }
    }

    fn values(response: &BulkTimelinesResponse, key: &str) -> Vec<f64> {
        match response.entries.get(key).unwrap() {
            BulkTimelinesResponseEntry::Ok {
                data: ResourceTimeline::Binned(data),
                ..
            } => data.capacities_values["capacity"].clone(),
            _ => panic!("expected binned ok response"),
        }
    }

    fn response_span(response: &BulkTimelinesResponse, key: &str) -> (f64, f64) {
        match response.entries.get(key).unwrap() {
            BulkTimelinesResponseEntry::Ok { config, .. } => {
                (config.span.start(), config.span.end())
            }
            _ => panic!("expected ok response"),
        }
    }

    fn fsm_ids(response: &BulkTimelinesResponse, key: &str) -> Vec<Uuid> {
        match response.entries.get(key).unwrap() {
            BulkTimelinesResponseEntry::Ok {
                data: ResourceTimeline::Binned(data),
                ..
            } => data.long_fsms.iter().map(|fsm| fsm.id).collect(),
            _ => panic!("expected binned ok response"),
        }
    }

    fn assert_error(response: &BulkTimelinesResponse, key: &str) {
        assert!(
            matches!(
                response.entries.get(key),
                Some(BulkTimelinesResponseEntry::Error { .. })
            ),
            "expected error entry for {key}, got {:?}",
            response.entries
        );
    }

    fn assert_close(actual: &[f64], expected: &[f64]) {
        assert_eq!(actual.len(), expected.len());
        for (idx, (actual, expected)) in actual.iter().zip(expected.iter()).enumerate() {
            assert!(
                (actual - expected).abs() < 1e-9,
                "value at index {idx} differs: actual={actual}, expected={expected}"
            );
        }
    }

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .build()
            .unwrap()
            .block_on(future)
    }

    /// Missing series leave zeros in their original bins when chunks are combined.
    #[test]
    fn missing_series_preserve_bin_positions() {
        let span = SpanNanoSec::try_new(0, to_nanosecs(3.0)).unwrap();
        for by_state in [false, true] {
            let chunks = [0.0, 1.0, 2.0].map(|start| {
                let config = TimelineConfig {
                    start,
                    end: start + 1.0,
                    num_bins: 1,
                }
                .try_into_binned_span(0)
                .unwrap()
                .try_to_secs_relative(0)
                .unwrap();
                let mut values = HashMap::new();
                let mut by_state_values = HashMap::new();
                if start == 1.0 {
                    values.insert("bytes".into(), vec![42.0]);
                    by_state_values.insert(
                        "bytes".into(),
                        HashMap::from([("running".into(), vec![42.0])]),
                    );
                }
                let data = if by_state {
                    ResourceTimeline::BinnedByState(ResourceTimelineBinnedByState {
                        config,
                        capacities_states_values: by_state_values,
                        long_fsms: vec![],
                    })
                } else {
                    ResourceTimeline::Binned(ResourceTimelineBinned {
                        config,
                        capacities_values: values,
                        long_fsms: vec![],
                    })
                };
                SingleTimelineResponse { config, data }
            });
            let combined = combine_chunks(&chunks, span).unwrap();
            let values = match &combined.data {
                ResourceTimeline::Binned(data) => &data.capacities_values["bytes"],
                ResourceTimeline::BinnedByState(data) => {
                    &data.capacities_states_values["bytes"]["running"]
                }
            };
            assert_eq!(values, &[0.0, 42.0, 0.0]);
        }
    }

    #[test]
    fn zoom_level_is_clamped_for_tiny_viewports() {
        let zoom_level = determine_zoom_level(1, 100);

        assert_eq!(zoom_level, 100);
        assert_eq!(100 / zoom_level, 1);
        assert_eq!(determine_zoom_level(1, u64::MAX), u64::MAX);
        assert_eq!(u64::MAX / determine_zoom_level(1, u64::MAX), 1);
    }

    /// Reloading a longer recording must give the same bins as a fresh cache.
    #[test]
    fn longer_recording_changes_chunk_boundaries() {
        async fn fetch(cache: &TimelineCache, seconds: f64) -> (Vec<f64>, Vec<f64>) {
            let analyzer = Arc::new(TestAnalyzer::new());
            let engine_id = analyzer.engine_id;
            let duration = to_nanosecs(seconds);
            let single = cache
                .cached_single_timeline(
                    Arc::clone(&analyzer),
                    engine_id,
                    duration,
                    single_request(0.0, 1.0),
                )
                .await
                .unwrap();
            let ResourceTimeline::Binned(data) = single.data else {
                panic!("expected binned timeline");
            };
            let bulk = cache
                .cached_bulk_timeline(
                    analyzer,
                    engine_id,
                    duration,
                    request(vec![("a", 0.0, 1.0, None)]),
                )
                .await
                .unwrap();
            (
                data.capacities_values["capacity"].clone(),
                values(&bulk, "a"),
            )
        }

        block_on(async {
            // Both durations select the same zoom level but produce different bin widths.
            let cache = TimelineCache::new();
            let original = fetch(&cache, 7.0).await;
            let reloaded = fetch(&cache, 7.07).await;
            let fresh = fetch(&TimelineCache::new(), 7.07).await;
            assert_ne!(original, fresh);
            assert_eq!(reloaded, fresh);
        });
    }

    /// Four bins cannot divide a 10 ns chunk evenly. Each bin must appear only once.
    #[test]
    fn single_timeline_keeps_bins_aligned_across_chunks() {
        block_on(async {
            let analyzer = Arc::new(TestAnalyzer::new());
            let response = TimelineCache::new()
                .cached_single_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    20,
                    single_request(0.0, to_secs(20)),
                )
                .await
                .unwrap();
            let ResourceTimeline::Binned(data) = response.data else {
                panic!("expected binned timeline");
            };
            let starts = (0..20).step_by(2).map(to_secs).collect::<Vec<_>>();
            assert_eq!(data.capacities_values["capacity"], starts);
            assert_eq!(response.config.span.end(), to_secs(20));
        });
    }

    /// A short final chunk must keep the same bin width as the preceding chunks.
    #[test]
    fn bulk_timeline_keeps_bins_aligned_across_chunks() {
        block_on(async {
            let analyzer = Arc::new(TestAnalyzer::new());
            let response = TimelineCache::new()
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    20,
                    request(vec![("a", 0.0, to_secs(20), None)]),
                )
                .await
                .unwrap();
            let starts = (0..20).step_by(2).map(to_secs).collect::<Vec<_>>();
            assert_eq!(values(&response, "a"), starts);
            assert_eq!(response_span(&response, "a").1, to_secs(20));
        });
    }

    #[test]
    fn bulk_timeline_clamps_tiny_viewport_to_nonzero_chunk_duration() {
        block_on(async {
            let analyzer = Arc::new(TestAnalyzer::new());
            let cache = TimelineCache::new();

            let response = cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request(vec![("a", 0.0, 1e-9, None)]),
                )
                .await
                .unwrap();

            let spans = analyzer.call_entries();
            assert_eq!(spans.len(), 1);
            assert_close(&[spans[0].start, spans[0].end], &[0.0, 1e-9]);
            assert_close(
                &[
                    response_span(&response, "a").0,
                    response_span(&response, "a").1,
                ],
                &[0.0, 1e-9],
            );
        });
    }

    #[test]
    fn single_timeline_clamps_tiny_viewport_to_nonzero_chunk_duration() {
        block_on(async {
            let analyzer = Arc::new(TestAnalyzer::new());
            let cache = TimelineCache::new();

            let response = cache
                .cached_single_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    single_request(0.0, 1e-9),
                )
                .await
                .unwrap();

            assert_close(
                &[response.config.span.start(), response.config.span.end()],
                &[0.0, 1e-9],
            );
        });
    }

    /// Short windows must respect the requested bin limit even when chunks use fewer bins.
    #[test]
    fn validates_bin_count_before_chunking() {
        fn status<T>(result: ServerResult<T>) -> StatusCode {
            result.map_or_else(StatusCode::from, |_| StatusCode::OK)
        }

        block_on(async {
            let cache = TimelineCache::new();
            let analyzer = Arc::new(TestAnalyzer::new());
            let engine_id = analyzer.engine_id;
            let limit = u16::try_from(MAX_TIMELINE_BINS).unwrap();
            for (num_bins, expected) in [
                (limit, StatusCode::OK),
                (limit + 1, StatusCode::BAD_REQUEST),
            ] {
                let config = TimelineConfig {
                    start: 0.0,
                    end: 10e-6,
                    num_bins,
                };
                let mut single = single_request(config.start, config.end);
                single.entry = single.entry.with_config(config);
                let result = cache
                    .cached_single_timeline(
                        Arc::clone(&analyzer),
                        engine_id,
                        MODEL_DURATION,
                        single.clone(),
                    )
                    .await;
                assert_eq!(status(result), expected);

                let other = request(vec![("b", 0.0, 1.0, None)])
                    .entries
                    .remove("b")
                    .unwrap();
                for second in [other.clone().with_config(config), other] {
                    let bulk = BulkTimelineRequest {
                        app_params: single.app_params.clone(),
                        entries: [("a".into(), single.entry.clone()), ("b".into(), second)].into(),
                    };
                    let result = cache
                        .cached_bulk_timeline(
                            Arc::clone(&analyzer),
                            engine_id,
                            MODEL_DURATION,
                            bulk,
                        )
                        .await;
                    assert_eq!(status(result), expected);
                }
            }
        });
    }

    /// Entries with different windows or bin counts cannot share cached chunks.
    #[test]
    fn mixed_timeline_configs_bypass_cache() {
        let mut batch = request(vec![("a", 30.0, 40.0, None), ("b", 50.0, 60.0, None)]);
        assert!(compute_chunk_geometry(MODEL_DURATION, &batch).is_none());

        let config = TimelineConfig {
            num_bins: 8,
            ..*batch.entries["a"].config()
        };
        let entry = batch.entries["b"].clone().with_config(config);
        batch.entries.insert("b".into(), entry);
        assert!(compute_chunk_geometry(MODEL_DURATION, &batch).is_none());
    }

    #[test]
    fn cold_bulk_fetches_canonical_chunks_not_original_viewport() {
        block_on(async {
            let analyzer = Arc::new(TestAnalyzer::new());
            let cache = TimelineCache::new();

            let response = cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request(vec![("a", 30.0, 80.0, None)]),
                )
                .await
                .unwrap();

            let spans = analyzer
                .call_entries()
                .into_iter()
                .map(|call| (call.start, call.end))
                .collect::<Vec<_>>();
            assert_eq!(spans, vec![(25.0, 50.0), (50.0, 75.0), (75.0, 100.0)]);
            assert_close(
                &values(&response, "a"),
                &[25.0, 31.25, 37.5, 43.75, 50.0, 56.25, 62.5, 68.75, 75.0],
            );
            assert_close(
                &[
                    response_span(&response, "a").0,
                    response_span(&response, "a").1,
                ],
                &[25.0, 81.25],
            );
        });
    }

    #[test]
    fn panned_bulk_view_reuses_overlapping_cached_chunks() {
        block_on(async {
            let analyzer = Arc::new(TestAnalyzer::new());
            let cache = TimelineCache::new();

            cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request(vec![("a", 25.0, 75.0, None)]),
                )
                .await
                .unwrap();
            let response = cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request(vec![("a", 30.0, 80.0, None)]),
                )
                .await
                .unwrap();

            let spans = analyzer
                .call_entries()
                .into_iter()
                .map(|call| (call.start, call.end))
                .collect::<Vec<_>>();
            assert_eq!(spans, vec![(25.0, 50.0), (50.0, 75.0), (75.0, 100.0)]);
            assert_close(
                &values(&response, "a"),
                &[25.0, 31.25, 37.5, 43.75, 50.0, 56.25, 62.5, 68.75, 75.0],
            );
        });
    }

    #[test]
    fn partial_bulk_entry_miss_fetches_only_new_entry_for_cached_chunks() {
        block_on(async {
            let analyzer = Arc::new(TestAnalyzer::with_series_offsets(HashMap::from([
                ("b".to_string(), 100),
                ("c".to_string(), 200),
            ])));
            let cache = TimelineCache::new();

            cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request(vec![("a", 25.0, 75.0, None), ("b", 25.0, 75.0, None)]),
                )
                .await
                .unwrap();
            let response = cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request(vec![
                        ("a", 25.0, 75.0, None),
                        ("b", 25.0, 75.0, None),
                        ("c", 25.0, 75.0, None),
                    ]),
                )
                .await
                .unwrap();

            let calls = analyzer.call_keys_by_call();
            assert_eq!(
                calls
                    .iter()
                    .filter(|keys| keys.as_slice() == ["a", "b"])
                    .count(),
                2
            );
            assert_eq!(
                calls.iter().filter(|keys| keys.as_slice() == ["c"]).count(),
                2
            );
            assert_close(
                &values(&response, "c"),
                &[225.0, 231.25, 237.5, 243.75, 250.0, 256.25, 262.5, 268.75],
            );
        });
    }

    #[test]
    fn operator_filter_is_part_of_chunk_cache_key() {
        block_on(async {
            let analyzer = Arc::new(TestAnalyzer::new());
            let cache = TimelineCache::new();
            let first_operator = Uuid::from_u128(6);
            let second_operator = Uuid::from_u128(7);

            cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request(vec![("a", 25.0, 75.0, Some(first_operator))]),
                )
                .await
                .unwrap();
            let response = cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request(vec![("a", 25.0, 75.0, Some(second_operator))]),
                )
                .await
                .unwrap();

            let operator_ids = analyzer
                .call_entries()
                .into_iter()
                .map(|call| call.operator_ids)
                .collect::<Vec<_>>();
            assert_eq!(
                operator_ids
                    .iter()
                    .filter(|ids| ids.as_slice() == [first_operator])
                    .count(),
                2
            );
            assert_eq!(
                operator_ids
                    .iter()
                    .filter(|ids| ids.as_slice() == [second_operator])
                    .count(),
                2
            );
            assert_eq!(fsm_ids(&response, "a"), vec![second_operator]);
        });
    }

    #[test]
    fn operator_filter_order_and_duplicates_do_not_change_chunk_cache_key() {
        block_on(async {
            let analyzer = Arc::new(TestAnalyzer::new());
            let cache = TimelineCache::new();
            let first_operator = Uuid::from_u128(6);
            let second_operator = Uuid::from_u128(7);

            cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request_with_operator_ids(vec![(
                        "a",
                        25.0,
                        75.0,
                        vec![first_operator, second_operator],
                    )]),
                )
                .await
                .unwrap();
            let calls_after_first_request = analyzer.call_entries().len();

            let response = cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request_with_operator_ids(vec![(
                        "a",
                        25.0,
                        75.0,
                        vec![second_operator, first_operator, second_operator],
                    )]),
                )
                .await
                .unwrap();

            assert_eq!(analyzer.call_entries().len(), calls_after_first_request);
            assert_eq!(
                fsm_ids(&response, "a"),
                vec![first_operator, second_operator]
            );
        });
    }

    #[test]
    fn bulk_entry_errors_are_not_dropped_on_cold_or_partial_miss() {
        block_on(async {
            let analyzer = Arc::new(TestAnalyzer::with_series_offsets(HashMap::from([(
                "bad".to_string(),
                999,
            )])));
            let cache = TimelineCache::new();

            let cold_response = cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request(vec![("bad", 25.0, 75.0, None)]),
                )
                .await
                .unwrap();
            assert_error(&cold_response, "bad");

            cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request(vec![("a", 25.0, 75.0, None)]),
                )
                .await
                .unwrap();
            let partial_response = cache
                .cached_bulk_timeline(
                    Arc::clone(&analyzer),
                    analyzer.engine_id,
                    MODEL_DURATION,
                    request(vec![("a", 25.0, 75.0, None), ("bad", 25.0, 75.0, None)]),
                )
                .await
                .unwrap();
            assert_error(&partial_response, "bad");
            assert_close(
                &values(&partial_response, "a"),
                &[25.0, 31.25, 37.5, 43.75, 50.0, 56.25, 62.5, 68.75],
            );
        });
    }
}
