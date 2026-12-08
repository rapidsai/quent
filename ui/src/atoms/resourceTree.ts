// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { atom } from 'jotai';
import {
  EMPTY_RESOURCE_FILTER,
  type ResourceFilter,
} from '@/features/resource-filter/resourceFilter';

/**
 * Per-query resource-tree state. Lives at the per-query Jotai provider scope
 * (keyed by engine and query in `routes/profile.engine.$engineId.tsx`) so it
 * persists across `/timeline` ↔ `/operators` tab switches and resets on
 * query change.
 */

export const expandedIdsAtom = atom<Set<string>>(new Set<string>());
/** Ids the app opens by itself (disclosure owners and chart rows). Not user choices, so links skip them. */
export const defaultExpandedIdsAtom = atom<Set<string>>(new Set<string>());
/** Default-open ids a shared link says the sender closed. The receiver's defaults leave them closed. */
export const sharedCollapsedIdsAtom = atom<Set<string>>(new Set<string>());
export const initializedDisclosureIdsAtom = atom<Set<string>>(new Set<string>());
export const pinnedIdsAtom = atom<Set<string>>(new Set<string>());
export const pinnedCollapsedAtom = atom(false);
export const pinnedPanelSizeAtom = atom<number | undefined>(undefined);
export const selectedTypesAtom = atom<Map<string, string>>(new Map<string, string>());
export const selectedFsmTypesAtom = atom<Map<string, string | null>>(
  new Map<string, string | null>()
);
export const selectedTimelineEntityIdAtom = atom<string | null>(null);
export const rootResourceTypeAtom = atom<string | null>(null);
export const selectedNvtxDomainAtom = atom<string | null>(null);
export const selectedNvtxCategoriesAtom = atom<Map<string, string>>(new Map());
export const resourceFilterAtom = atom<ResourceFilter>(EMPTY_RESOURCE_FILTER);
