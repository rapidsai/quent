// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { StatisticField } from '@quent/utils';

export const OPERATOR_TABLE_PERSIST_KEY = 'operatorTable';
export const OPERATOR_TABLE_INDEX_ORDER = [
  'Plan',
  'Worker',
  'Logical Operator Type',
  'Logical Operator Instance',
  'Physical Operator Type',
  'Physical Operator Instance',
] as const;
export type OperatorTableIndexKey = (typeof OPERATOR_TABLE_INDEX_ORDER)[number];

export const DEFAULT_OPERATOR_TABLE_ENABLED: Record<OperatorTableIndexKey, boolean> = {
  Plan: true,
  Worker: true,
  'Logical Operator Type': false,
  'Logical Operator Instance': false,
  'Physical Operator Type': true,
  'Physical Operator Instance': false,
};

const LEGACY_OPERATOR_TABLE_INDEX_ORDER = [
  'partition',
  'parent_item_type',
  'parent_item',
  'item_type',
  'item',
] as const;
type LegacyOperatorTableIndexKey = (typeof LEGACY_OPERATOR_TABLE_INDEX_ORDER)[number];

export const OPERATOR_TABLE_DEEP_LINK_GROUPS = [
  ...LEGACY_OPERATOR_TABLE_INDEX_ORDER,
  ...OPERATOR_TABLE_INDEX_ORDER,
] as const;

const LEGACY_OPERATOR_TABLE_GROUPS: Record<
  LegacyOperatorTableIndexKey,
  readonly OperatorTableIndexKey[]
> = {
  partition: ['Plan', 'Worker'],
  parent_item_type: ['Logical Operator Type'],
  parent_item: ['Logical Operator Instance'],
  item_type: ['Physical Operator Type'],
  item: ['Physical Operator Instance'],
};

export function normalizeOperatorTableGroups(
  groups: readonly (typeof OPERATOR_TABLE_DEEP_LINK_GROUPS)[number][]
): OperatorTableIndexKey[] {
  const normalized = groups.flatMap(group =>
    group in LEGACY_OPERATOR_TABLE_GROUPS
      ? LEGACY_OPERATOR_TABLE_GROUPS[group as LegacyOperatorTableIndexKey]
      : [group as OperatorTableIndexKey]
  );
  return [...new Set(normalized)];
}

export function normalizeOperatorTableStat(stat: string): string {
  return stat === 'duration_s' ? 'Duration (s)' : stat;
}

export interface OperatorTableGroupRow {
  worker: string;
  plan: string;
  logicalOperatorType: string;
  logicalOperatorInstance: string;
  physicalOperatorType: string;
  physicalOperatorInstance: string;
}

export interface OperatorNumericFormat {
  fieldName: string;
  quantity?: string;
}

export interface OperatorTableRow extends OperatorTableGroupRow {
  scopeId: string;
  itemType: string;
  itemName: string;
  itemId: string;
  stats: StatisticField[];
}
