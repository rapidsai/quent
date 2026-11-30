// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { OptionMultiSelectOption } from '@quent/components';

const GROUP_BY_ORDER = [
  'Plan',
  'Worker',
  'Logical Operator Type',
  'Logical Operator Instance',
  'Physical Operator Type',
  'Physical Operator Instance',
];
const DEFAULT_GROUP_BY = ['Plan', 'Worker', 'Physical Operator Type'];
const GROUP_BY_ORDER_INDEX = new Map(GROUP_BY_ORDER.map((name, index) => [name, index]));
const HIDDEN_GROUP_BY_COLUMNS = new Set(['Plan ID', 'Operator ID']);
const NUMERIC_TYPES = new Set(['float', 'integer']);
const STATISTIC_PREFIX = 'Statistic: ';

export interface PerspectiveControls {
  groupByOptions: OptionMultiSelectOption[];
  columnOptions: OptionMultiSelectOption[];
  groupBy: string[];
  columns: string[];
}

export type PerspectiveDropPosition = 'before' | 'after';

export function defaultPerspectiveGroupBy(options: OptionMultiSelectOption[]): string[] {
  const available = new Set(options.map(option => option.value));
  return DEFAULT_GROUP_BY.filter(name => available.has(name));
}

export function displayPerspectiveColumnName(name: string): string {
  return name.startsWith(STATISTIC_PREFIX) ? name.slice(STATISTIC_PREFIX.length) : name;
}

function perspectiveColumnOption(value: string): OptionMultiSelectOption {
  const label = displayPerspectiveColumnName(value);
  return label === value ? { value, label } : { value, label, title: value };
}

export function buildPerspectiveControls(schema: Record<string, string>): PerspectiveControls {
  const entries = Object.entries(schema);
  const dimensions = entries
    .filter(([name, type]) => !NUMERIC_TYPES.has(type) && !HIDDEN_GROUP_BY_COLUMNS.has(name))
    .map(([name]) => name)
    .sort(
      (left, right) =>
        (GROUP_BY_ORDER_INDEX.get(left) ?? Number.MAX_SAFE_INTEGER) -
        (GROUP_BY_ORDER_INDEX.get(right) ?? Number.MAX_SAFE_INTEGER)
    );
  const measures = entries.filter(([, type]) => NUMERIC_TYPES.has(type)).map(([name]) => name);
  const groupByOptions = dimensions.map(perspectiveColumnOption);
  const columnOptions = measures.map(perspectiveColumnOption);

  return {
    groupByOptions,
    columnOptions,
    groupBy: defaultPerspectiveGroupBy(groupByOptions),
    columns: measures,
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
