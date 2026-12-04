// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { OptionMultiSelectOption } from '@quent/components';
import type { Filter } from '@perspective-dev/client';
import type { SortingState } from '@tanstack/react-table';
import type { AggMode } from '@quent/utils';
import {
  DEFAULT_OPERATOR_TABLE_ENABLED,
  OPERATOR_TABLE_INDEX_ORDER,
  type OperatorTableIndexKey,
} from './types';

const NUMERIC_TYPES = new Set(['float', 'integer']);
const STATISTIC_PREFIX = 'Statistic: ';
const HAS_VISIBLE_VALUE_EXPRESSION = '__quent_has_visible_value';
const PERSPECTIVE_AGGREGATES = {
  value: 'sum',
  sum: 'sum',
  mean: 'avg',
  min: 'min',
  max: 'max',
  stdev: 'stddev',
} as const satisfies Record<AggMode, string>;

export interface PerspectiveControls {
  groupByOptions: OptionMultiSelectOption[];
  columnOptions: OptionMultiSelectOption[];
}

export type PerspectiveDropPosition = 'before' | 'after';
export type PerspectiveAggregate = (typeof PERSPECTIVE_AGGREGATES)[AggMode];
export type PerspectiveSort = [string, 'asc' | 'desc'];

export function defaultPerspectiveGroupBy(options: OptionMultiSelectOption[]): string[] {
  const available = new Set(options.map(option => option.value));
  return OPERATOR_TABLE_INDEX_ORDER.filter(
    name => available.has(name) && DEFAULT_OPERATOR_TABLE_ENABLED[name]
  );
}

export function resolvePerspectiveGroupBy(
  options: readonly OptionMultiSelectOption[],
  activeIndexKeys: readonly string[]
): string[] {
  const available = new Set(options.map(option => option.value));
  return activeIndexKeys.filter(key => available.has(key));
}

export function resolvePerspectiveColumns(
  options: readonly OptionMultiSelectOption[],
  selectedStats: ReadonlySet<string> | null,
  statOrder: readonly string[] | null
): string[] {
  const allColumns = options.map(option => option.value);
  let ordered = allColumns;
  if (statOrder) {
    const available = new Set(allColumns);
    ordered = statOrder.filter(column => available.has(column));
    for (const column of allColumns) {
      if (!ordered.includes(column)) {
        ordered.push(column);
      }
    }
  }
  return selectedStats ? ordered.filter(column => selectedStats.has(column)) : ordered;
}

export function displayPerspectiveColumnName(name: string): string {
  return name.startsWith(STATISTIC_PREFIX) ? name.slice(STATISTIC_PREFIX.length) : name;
}

function perspectiveColumnOption(value: string): OptionMultiSelectOption {
  const label = displayPerspectiveColumnName(value);
  return label === value ? { value, label } : { value, label, title: value };
}

export function buildPerspectiveControls(schema: Record<string, string>): PerspectiveControls {
  const dimensions = OPERATOR_TABLE_INDEX_ORDER.filter(
    name => name in schema && !NUMERIC_TYPES.has(schema[name])
  );
  const measures = Object.entries(schema)
    .filter(([, type]) => NUMERIC_TYPES.has(type))
    .map(([name]) => name);

  return {
    groupByOptions: dimensions.map(perspectiveColumnOption),
    columnOptions: measures.map(perspectiveColumnOption),
  };
}

export function buildPerspectiveColumnConfig(columns: string[]) {
  return Object.fromEntries(
    columns.map(column => [
      column,
      {
        fg_mode: 'disabled' as const,
        bg_mode: 'disabled' as const,
      },
    ])
  );
}

export function buildPerspectiveAggregates(
  columns: readonly string[],
  aggMode: AggMode
): Record<string, PerspectiveAggregate> {
  return Object.fromEntries(
    columns.map(column => [column, PERSPECTIVE_AGGREGATES[aggMode]])
  ) as Record<string, PerspectiveAggregate>;
}

export function buildPerspectiveSort(sorting: SortingState): PerspectiveSort[] {
  return sorting.map(({ id, desc }) => [id, desc ? 'desc' : 'asc']);
}

export function buildPerspectiveRowFilter(
  columns: readonly string[],
  includedPlanIds: readonly string[]
): { expressions: Record<string, string>; filter: Filter[] } {
  const visibleValueExpression =
    columns.length > 0
      ? columns
          .map(column => `is_not_null("${column.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}")`)
          .join(' or ')
      : 'false';
  return {
    expressions: { [HAS_VISIBLE_VALUE_EXPRESSION]: visibleValueExpression },
    filter: [
      ['Plan ID', 'in', [...includedPlanIds]],
      [HAS_VISIBLE_VALUE_EXPRESSION, '==', true],
    ],
  };
}

export function parsePerspectiveSort(
  sort: readonly (readonly [string, string])[] | undefined
): SortingState {
  return (sort ?? []).map(([id, direction]) => ({
    id,
    desc: direction.startsWith('desc'),
  }));
}

export function isOperatorTableIndexKey(value: string): value is OperatorTableIndexKey {
  return OPERATOR_TABLE_INDEX_ORDER.includes(value as OperatorTableIndexKey);
}

export function togglePerspectiveControl(selected: string[], value: string): string[] {
  return selected.includes(value)
    ? selected.filter(option => option !== value)
    : [...selected, value];
}

export function reorderPerspectiveColumns(
  columns: readonly string[],
  draggedColumn: string,
  targetColumn: string,
  position: PerspectiveDropPosition
): string[] {
  if (draggedColumn === targetColumn || !columns.includes(draggedColumn)) {
    return [...columns];
  }
  const reordered = columns.filter(column => column !== draggedColumn);
  const targetIndex = reordered.indexOf(targetColumn);
  if (targetIndex < 0) {
    return [...columns];
  }
  reordered.splice(targetIndex + (position === 'after' ? 1 : 0), 0, draggedColumn);
  return reordered;
}
