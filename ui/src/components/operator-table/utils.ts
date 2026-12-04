// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import {
  flattenStatistics,
  statisticFieldLabel,
  statisticFieldName,
  workerDisplayName,
  type Operator,
  type Plan,
  type QueryEntities,
  type Statistic,
} from '@quent/utils';
import { parseCustomStatistics } from '@quent/components';
import type {
  OperatorNumericFormat,
  OperatorTableGroupRow,
  OperatorTableIndexKey,
  OperatorTableRow,
} from './types';

function resolveOperatorGroupRow(
  entities: QueryEntities,
  logicalPlanIds: ReadonlySet<string>,
  logicalOperatorIds: ReadonlySet<string>,
  plan: Plan,
  workerPart: string,
  planPart: string,
  op: Operator
): OperatorTableGroupRow {
  const itemName = op.instance_name ?? op.id;
  const itemType = op.operator_type_name ?? '-';
  const parentOps = (op.parent_operator_ids ?? [])
    .map(id => entities.operators[id])
    .filter((parent): parent is NonNullable<typeof parent> => parent != null);
  const parentTypes = parentOps
    .map(parent => parent.operator_type_name)
    .filter((type): type is string => Boolean(type));
  const parentItemType = parentTypes.length > 0 ? [...new Set(parentTypes)].join(', ') : '-';
  const parentItemName =
    parentOps.length > 0
      ? parentOps.map(parent => parent.instance_name ?? parent.id).join(', ')
      : '-';
  const hasLogicalParent = parentOps.length > 0;
  const isLogical = logicalPlanIds.has(plan.id) || logicalOperatorIds.has(op.id);

  return {
    worker: workerPart,
    plan: planPart,
    logicalOperatorType: hasLogicalParent ? parentItemType : isLogical ? itemType : '-',
    logicalOperatorInstance: hasLogicalParent ? parentItemName : isLogical ? itemName : '-',
    physicalOperatorType: !isLogical || hasLogicalParent ? itemType : '-',
    physicalOperatorInstance: !isLogical || hasLogicalParent ? itemName : '-',
  };
}

function collectLogicalSets(entities: QueryEntities) {
  const logicalPlanIds = new Set(
    Object.values(entities.plans).flatMap(plan => (plan?.parent ? [plan.parent] : []))
  );
  const logicalOperatorIds = new Set(
    Object.values(entities.operators).flatMap(operator => operator?.parent_operator_ids ?? [])
  );
  return { logicalPlanIds, logicalOperatorIds };
}

export function getOperatorTableGroupId(
  row: OperatorTableGroupRow,
  group: OperatorTableIndexKey
): string {
  switch (group) {
    case 'Plan':
      return row.plan;
    case 'Worker':
      return row.worker;
    case 'Logical Operator Type':
      return row.logicalOperatorType;
    case 'Logical Operator Instance':
      return row.logicalOperatorInstance;
    case 'Physical Operator Type':
      return row.physicalOperatorType;
    case 'Physical Operator Instance':
      return row.physicalOperatorInstance;
  }
}

export function areOperatorRowsAggregating(
  rows: readonly OperatorTableGroupRow[],
  activeKeys: readonly OperatorTableIndexKey[]
): boolean {
  if (rows.length <= 1) {
    return false;
  }
  if (activeKeys.length === 0) {
    return true;
  }
  const seen = new Set<string>();
  for (const row of rows) {
    const bucketKey = activeKeys.map(key => getOperatorTableGroupId(row, key)).join('\0');
    if (seen.has(bucketKey)) {
      return true;
    }
    seen.add(bucketKey);
  }
  return false;
}

/** Lightweight group-key projection matching the Arrow operator table buckets. */
export function buildOperatorGroupRows(
  entities: QueryEntities,
  includedPlanIds: ReadonlySet<string>
): OperatorTableGroupRow[] {
  if (includedPlanIds.size === 0) {
    return [];
  }
  const { logicalPlanIds, logicalOperatorIds } = collectLogicalSets(entities);
  const rows: OperatorTableGroupRow[] = [];
  for (const op of Object.values(entities.operators)) {
    if (!op?.plan_id || !includedPlanIds.has(op.plan_id)) {
      continue;
    }
    const plan = entities.plans[op.plan_id];
    if (!plan) {
      continue;
    }
    const worker = plan.worker_id ? entities.workers[plan.worker_id] : undefined;
    const workerPart = worker ? workerDisplayName(worker) : (plan.worker_id ?? '-');
    const planPart = plan.instance_name ?? plan.id;
    rows.push(
      resolveOperatorGroupRow(
        entities,
        logicalPlanIds,
        logicalOperatorIds,
        plan,
        workerPart,
        planPart,
        op
      )
    );
  }
  return rows;
}

/** Extracts display field names and consistent quantities without building full operator rows. */
export function buildOperatorNumericFormats(
  entities: QueryEntities,
  includedPlanIds: ReadonlySet<string>
): Map<string, OperatorNumericFormat> {
  const formats = new Map<string, { fieldName: string; quantities: Set<string | undefined> }>();
  if (includedPlanIds.size === 0) {
    return new Map();
  }

  for (const op of Object.values(entities.operators)) {
    if (
      !op?.plan_id ||
      !includedPlanIds.has(op.plan_id) ||
      !op.statistics?.custom_statistics.length
    ) {
      continue;
    }
    for (const field of flattenStatistics(parseCustomStatistics(op))) {
      const label = statisticFieldLabel(field);
      const current = formats.get(label);
      if (current) {
        current.quantities.add(field.quantity);
      } else {
        formats.set(label, {
          fieldName: statisticFieldName(field),
          quantities: new Set([field.quantity]),
        });
      }
    }
  }

  return new Map(
    [...formats].map(([column, format]) => [
      column,
      {
        fieldName: format.fieldName,
        ...(format.quantities.size === 1 && !format.quantities.has(undefined)
          ? { quantity: [...format.quantities][0] }
          : {}),
      },
    ])
  );
}

/** Flatten `QueryEntities` into one row per operator across the given plans. */
export function buildOperatorRows(
  entities: QueryEntities,
  includedPlanIds: Set<string>
): OperatorTableRow[] {
  const rows: OperatorTableRow[] = [];
  const { logicalPlanIds, logicalOperatorIds } = collectLogicalSets(entities);
  const plans = Object.values(entities.plans)
    .filter((p): p is NonNullable<typeof p> => p != null && includedPlanIds.has(p.id))
    .sort((a, b) => {
      const wA = a.worker_id ?? '';
      const wB = b.worker_id ?? '';
      if (wA !== wB) {
        return wA.localeCompare(wB);
      }
      return a.id.localeCompare(b.id);
    });

  for (const plan of plans) {
    const worker = plan.worker_id ? entities.workers[plan.worker_id] : undefined;
    const workerPart = worker ? workerDisplayName(worker) : (plan.worker_id ?? '-');
    const planPart = plan.instance_name ?? plan.id;

    const ops = Object.values(entities.operators)
      .filter((op): op is NonNullable<typeof op> => op != null && op.plan_id === plan.id)
      .sort((a, b) => {
        const typeA = a.operator_type_name ?? '';
        const typeB = b.operator_type_name ?? '';
        if (typeA !== typeB) {
          return typeA.localeCompare(typeB);
        }
        const nameA = a.instance_name ?? a.id;
        const nameB = b.instance_name ?? b.id;
        return nameA.localeCompare(nameB);
      });

    for (const op of ops) {
      const itemName = op.instance_name ?? op.id;
      const itemType = op.operator_type_name ?? '-';
      const groupRow = resolveOperatorGroupRow(
        entities,
        logicalPlanIds,
        logicalOperatorIds,
        plan,
        workerPart,
        planPart,
        op
      );
      const duration = op.active_span ? op.active_span.end - op.active_span.start : null;
      const statistics: Statistic[] = [
        { key: 'duration_s', value: duration !== null ? Number(duration.toFixed(6)) : null },
        ...parseCustomStatistics(op),
      ];
      const stats = flattenStatistics(statistics).map(field => ({
        ...field,
        key: statisticFieldLabel(field),
      }));
      rows.push({
        ...groupRow,
        scopeId: plan.id,
        itemType,
        itemName,
        itemId: op.id,
        stats,
      });
    }
  }
  return rows;
}
