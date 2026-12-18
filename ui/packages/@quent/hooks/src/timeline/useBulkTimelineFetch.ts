// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useEffect, useMemo } from 'react';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useStore } from 'jotai';
import { fetchBulkTimelines, DEFAULT_STALE_TIME } from '@quent/client';
import type {
  TimelineRequest,
  OperatorFilter,
  BulkTimelinesResponse,
  ZoomRange,
  SingleTimelineResponse,
} from '@quent/utils';
import {
  getResourceTypeName,
  getFsmTypeName,
  setOperatorOnEntry,
  bulkEntryId,
  canonicalOperatorIds,
} from './timeline.utils';
import { bulkInitializedAtom, timelineCacheKey, timelineDataMapAtom } from '../atoms/timeline';

const EMPTY_OPERATOR_IDS: readonly string[] = [];

/**
 * Mirrors TimelineCacheParams so meta can be passed directly to timelineCacheKey.
 * Add new cache dimensions to TimelineCacheParams; this type follows automatically.
 */
export interface BulkTimelineIdMeta {
  resourceId: string;
  resourceTypeName: string;
  operatorIds: string[];
  fsmTypeName: string | null;
}

export interface MergedBulkEntries {
  entries: Record<string, TimelineRequest<OperatorFilter>>;
  idToMeta: Map<string, BulkTimelineIdMeta>;
  requestKey: string;
}

/**
 * Distributes a bulk timeline response into the record-based Jotai atom.
 * Skips entries whose status is not 'ok' or whose id has no meta mapping.
 */
export function applyBulkTimelineResponse(
  response: BulkTimelinesResponse,
  idToMeta: Map<string, BulkTimelineIdMeta>,
  store: ReturnType<typeof import('jotai').useStore>
): void {
  const updates: Record<string, SingleTimelineResponse> = {};
  for (const [id, entry] of Object.entries(response.entries)) {
    if (entry?.status !== 'ok') {
      continue;
    }
    const meta = idToMeta.get(id);
    if (!meta) {
      continue;
    }
    const key = timelineCacheKey(meta);
    updates[key] = { data: entry.data, config: entry.config };
  }
  if (Object.keys(updates).length > 0) {
    store.set(timelineDataMapAtom, prev => ({ ...prev, ...updates }));
  }
}

/**
 * Builds a single bulk request: each resource appears once (base) and once with
 * operatorIds when provided. Returns keyed entries, idToMeta map, and a stable requestKey.
 */
export function buildMergedBulkEntries(
  baseEntries: Record<string, TimelineRequest<OperatorFilter>>,
  operatorIds: readonly string[] | null | undefined
): MergedBulkEntries {
  const entries: Record<string, TimelineRequest<OperatorFilter>> = {};
  const idToMeta = new Map<string, BulkTimelineIdMeta>();
  const canonicalIds = canonicalOperatorIds(operatorIds);

  for (const [resourceId, params] of Object.entries(baseEntries)) {
    const resourceTypeName = getResourceTypeName(params);
    const fsmTypeName = getFsmTypeName(params);
    const baseId = bulkEntryId(resourceId);
    entries[baseId] = params;
    idToMeta.set(baseId, { resourceId, resourceTypeName, operatorIds: [], fsmTypeName });
    if (canonicalIds.length > 0) {
      const opId = bulkEntryId(resourceId, canonicalIds);
      const withOperator = setOperatorOnEntry(params, canonicalIds);
      entries[opId] = withOperator;
      idToMeta.set(opId, {
        resourceId,
        resourceTypeName,
        operatorIds: canonicalIds,
        fsmTypeName,
      });
    }
  }

  const requestKey = JSON.stringify({
    entries: Object.entries(baseEntries)
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([id, params]) => [
        id,
        'ResourceGroup' in params ? params.ResourceGroup.resource_type_name : '',
        'ResourceGroup' in params
          ? params.ResourceGroup.entity_filter.entity_type_name
          : params.Resource.entity_filter.entity_type_name,
      ]),
    operatorIds: canonicalIds,
  });

  return { entries, idToMeta, requestKey };
}

/**
 * Fetches bulk timeline data. Accepts base entries (keyed by resourceId) and optional
 * operatorIds; builds merged entries (base + operator variants) internally and distributes
 * results to the record-based Jotai atom.
 */
export function useBulkTimelineFetch({
  engineId,
  queryId,
  debouncedZoomRange,
  entries,
  operatorIds = EMPTY_OPERATOR_IDS,
  enabled = true,
}: {
  engineId: string;
  queryId: string;
  debouncedZoomRange: ZoomRange;
  entries: Record<string, TimelineRequest<OperatorFilter>>;
  operatorIds?: readonly string[];
  enabled?: boolean;
}) {
  const store = useStore();

  const {
    entries: mergedEntries,
    idToMeta,
    requestKey,
  } = useMemo(() => buildMergedBulkEntries(entries, operatorIds), [entries, operatorIds]);

  const { data, isFetched } = useQuery<BulkTimelinesResponse>({
    queryKey: ['bulkTimelines', engineId, queryId, debouncedZoomRange, requestKey],
    queryFn: () =>
      fetchBulkTimelines(engineId, {
        entries: mergedEntries,
        app_params: { query_id: queryId },
      }),
    staleTime: DEFAULT_STALE_TIME,
    enabled: enabled && idToMeta.size > 0,
    placeholderData: keepPreviousData,
  });

  useEffect(() => {
    if (!data) {
      return;
    }
    applyBulkTimelineResponse(data, idToMeta, store);
  }, [data, store, idToMeta]);

  useEffect(() => {
    if (isFetched) {
      store.set(bulkInitializedAtom, true);
    }
  }, [isFetched, store]);

  return data;
}
