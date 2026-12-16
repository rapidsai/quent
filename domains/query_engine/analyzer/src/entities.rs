// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generic entity-list query over any application FSM type.

use crate::AnalyzerResult;
use quent_analyzer::EntityHandle;
use quent_query_engine_ui::{EntityListItem, EntityListResponse, QueryEngineFsm};
use quent_time::{TimeNanoSec, TimeUnixNanoSec, span::SpanUnixNanoSec, to_nanosecs, to_secs};
use quent_ui::{
    entities::request::{EntityListFilter, EntitySortKey, Sort, SortDir},
    fsm::FiniteStateMachine,
    paginate::PageParams,
};
use rustc_hash::FxHashSet as HashSet;
use uuid::Uuid;

/// A single entity-list query with its scope already resolved to resource IDs.
pub struct ListQuery<'a> {
    pub scope: Option<&'a HashSet<Uuid>>,
    pub window: SpanUnixNanoSec,
    pub filter: &'a EntityListFilter,
    pub sort: Sort,
    pub page: Option<PageParams>,
    pub epoch: TimeUnixNanoSec,
}

/// List the FSMs matching the scope, window, and filters, ranked and paged.
///
/// When scoped, ranks by the longest matching usage in the window. Otherwise,
/// entities whose lifetimes intersect the window are included even without a usage.
pub fn list_entities<'a, F, I>(
    fsms: impl Iterator<Item = &'a F>,
    entity_type: &str,
    usage_spans: impl Fn(&'a F) -> I,
    operator_id: impl Fn(&F) -> Option<Uuid>,
    to_ui: impl Fn(&F, TimeUnixNanoSec) -> AnalyzerResult<FiniteStateMachine>,
    query: ListQuery<'_>,
) -> AnalyzerResult<EntityListResponse>
where
    F: EntityHandle + 'a,
    I: Iterator<Item = (Uuid, SpanUnixNanoSec)>,
{
    let ranked = fsms
        .filter(|_| {
            query
                .filter
                .entity_type_name
                .as_deref()
                .is_none_or(|name| name == entity_type)
        })
        .filter_map(|fsm| {
            let longest = usage_spans(fsm)
                .filter(|(id, _)| query.scope.is_none_or(|scope| scope.contains(id)))
                .filter_map(|(_, span)| span.intersection(&query.window))
                .map(|span| span.duration())
                .max();
            let metric = match query.scope {
                Some(_) => longest?,
                None => {
                    let span =
                        SpanUnixNanoSec::try_new(fsm.earliest_timestamp(), fsm.latest_timestamp())
                            .ok()?;
                    if !span.intersects(&query.window) {
                        return None;
                    }
                    longest.unwrap_or(0)
                }
            };
            let min_usage = query.filter.min_usage_s.map(to_nanosecs);
            min_usage
                .is_none_or(|t| metric >= t)
                .then_some((fsm, metric))
        })
        .collect();
    finalize(
        ranked,
        query.sort,
        query.page,
        query.epoch,
        operator_id,
        to_ui,
    )
}

/// Sort the scored candidates, slice the page, and convert to UI FSMs.
fn finalize<'a, F, O, C>(
    mut ranked: Vec<(&'a F, TimeNanoSec)>,
    sort: Sort,
    page: Option<PageParams>,
    epoch: TimeUnixNanoSec,
    operator_id: O,
    to_ui: C,
) -> AnalyzerResult<EntityListResponse>
where
    F: EntityHandle,
    O: Fn(&F) -> Option<Uuid>,
    C: Fn(&F, TimeUnixNanoSec) -> AnalyzerResult<FiniteStateMachine>,
{
    ranked.sort_by(|(fa, ma), (fb, mb)| {
        let by_key = match sort.key {
            EntitySortKey::UsageDuration => ma.cmp(mb),
        };
        let by_key = match sort.dir {
            SortDir::Asc => by_key,
            SortDir::Desc => by_key.reverse(),
        };
        by_key.then_with(|| fa.id().uuid().cmp(&fb.id().uuid()))
    });

    let total = ranked.len() as u32;

    let page_iter: Box<dyn Iterator<Item = (&F, TimeNanoSec)>> = match page {
        Some(p) => Box::new(
            ranked
                .into_iter()
                // Saturate so an out-of-range page skips everything (empty page)
                // instead of overflowing usize on a 32-bit target.
                .skip(p.page.saturating_mul(p.max) as usize)
                .take(p.max as usize),
        ),
        None => Box::new(ranked.into_iter()),
    };

    let items = page_iter
        .map(|(f, usage_duration)| {
            to_ui(f, epoch).map(|fsm| EntityListItem {
                usage_duration_s: to_secs(usage_duration),
                entity: QueryEngineFsm {
                    fsm,
                    operator_id: operator_id(f),
                },
            })
        })
        .collect::<AnalyzerResult<Vec<_>>>()?;

    Ok(EntityListResponse { items, total })
}
