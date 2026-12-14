// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { EntitiesTableState } from '@/atoms/entitiesTable';
import {
  DEFAULT_PAGE_SIZE,
  SORT_DESC,
  defaultEntityFilters,
  normalizePageSize,
  parseOptionalNumber,
  validateEntityFilters,
} from '@/components/entities-table/utils';
import type { ViewStateEntitiesState } from './viewState.schema';

export function nonEmpty<T extends object>(value: T): T | undefined {
  return Object.keys(value).length > 0 ? value : undefined;
}

/** Returns `null` when the entity filters are invalid and cannot be shared. */
export function captureEntitiesState(
  tableState: EntitiesTableState,
  durationSeconds: number
): ViewStateEntitiesState | null {
  const filters = tableState.filters ?? defaultEntityFilters(durationSeconds);
  if (validateEntityFilters(filters, durationSeconds).errors.length > 0) {
    return null;
  }
  const minUsageS = parseOptionalNumber(filters.minUsageS);
  const windowStart = parseOptionalNumber(filters.windowStart) ?? 0;
  const windowEnd = parseOptionalNumber(filters.windowEnd) ?? durationSeconds;
  const pageSize = normalizePageSize(filters.pageSize);
  const selectedEntityId = tableState.selectedEntityId ?? tableState.selected?.id;
  return {
    ...(filters.entityType ? { entityType: filters.entityType } : {}),
    ...(filters.resourceId ? { resourceId: filters.resourceId } : {}),
    ...(minUsageS !== null ? { minUsageS } : {}),
    ...(windowStart !== 0 || windowEnd !== durationSeconds
      ? { window: { start: windowStart, end: windowEnd } }
      : {}),
    ...(filters.sortDir !== SORT_DESC ? { sortDir: filters.sortDir } : {}),
    ...(pageSize !== DEFAULT_PAGE_SIZE ? { pageSize } : {}),
    ...(tableState.page > 0 ? { page: tableState.page } : {}),
    ...(selectedEntityId ? { selectedEntityId } : {}),
  };
}
