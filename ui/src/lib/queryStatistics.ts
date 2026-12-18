// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { parseCustomStatistics } from '@quent/components';
import {
  flattenStatistics,
  isNumericValue,
  statisticFieldLabel,
  statisticFieldName,
  type Operator,
  type QueryBundle,
} from '@quent/utils';

export interface OperatorTypeTime {
  type: string;
  seconds: number;
  operators: number;
}

export interface OperatorSample {
  operator: Operator;
  value: number | bigint;
}

export function operatorTypeShareBreakdown(samples: readonly OperatorSample[]) {
  const magnitudes = samples.map(({ operator, value }) => ({
    type: operator.operator_type_name,
    value: value < 0 ? -value : value,
    magnitude: Math.abs(Number(value)),
    negative: value < 0,
  }));
  const largest = magnitudes.reduce(
    (max, { magnitude }) => (Number.isFinite(magnitude) ? Math.max(max, magnitude) : max),
    0
  );
  const byType = new Map<
    Operator['operator_type_name'],
    { value: number | bigint; weight: number }
  >();
  let totalWeight = 0;
  let exactTotal: bigint | undefined = 0n;
  let signed = false;
  for (const { type, value, magnitude, negative } of magnitudes) {
    if (!Number.isFinite(magnitude) || magnitude === 0) {
      continue;
    }
    const weight = magnitude / largest;
    totalWeight += weight;
    exactTotal =
      exactTotal !== undefined && typeof value === 'bigint' ? exactTotal + value : undefined;
    signed ||= negative;
    const group = byType.get(type);
    if (group) {
      group.value =
        typeof group.value === 'bigint' && typeof value === 'bigint'
          ? group.value + value
          : Number(group.value) + magnitude;
      group.weight += weight;
    } else {
      byType.set(type, { value, weight });
    }
  }
  return {
    total: totalWeight === 0 ? 0 : (exactTotal ?? largest * totalWeight),
    signed,
    slices: [...byType]
      .sort(
        ([a, left], [b, right]) => right.weight - left.weight || (a ?? '').localeCompare(b ?? '')
      )
      .map(([type, { value, weight }]) => ({ type, value, share: weight / totalWeight })),
  };
}

export function selectSummaryOperators(
  { operators, plans }: Pick<QueryBundle['entities'], 'operators' | 'plans'>,
  selectedIds: ReadonlySet<string>
): Operator[] {
  const selected = Object.values(operators).filter(
    operator => selectedIds.size === 0 || selectedIds.has(operator.id)
  );
  const rolledUp = new Set<string>();
  for (const operator of selected) {
    const plan = operator.plan_id ? plans[operator.plan_id] : undefined;
    if (!plan || plan.worker_id === null) {
      continue;
    }
    for (const parentId of operator.parent_operator_ids) {
      const parentPlanId = operators[parentId]?.plan_id;
      if (parentPlanId && plans[parentPlanId]?.worker_id === null) {
        rolledUp.add(parentId);
      }
    }
  }
  return selected.filter(operator => !rolledUp.has(operator.id));
}

export interface OperatorStatisticLeader {
  key: string;
  label: string;
  fieldName: string;
  quantity?: string;
  value: number | bigint;
  operator: Operator;
  tied: number;
  minimum: number | bigint;
  mean: number;
  numericCount: number;
  samples: OperatorSample[];
}

export function rankOperatorStatistics(operators: Iterable<Operator>) {
  const times = new Map<string, OperatorTypeTime>();
  const operatorTimes: OperatorSample[] = [];
  const leaders = new Map<string, OperatorStatisticLeader>();

  for (const operator of operators) {
    const type = operator.operator_type_name ?? 'Unknown type';
    const span = operator.active_span;
    if (span) {
      const seconds = span.end - span.start;
      if (Number.isFinite(seconds) && seconds >= 0) {
        operatorTimes.push({ operator, value: seconds });
        const current = times.get(type);
        if (current) {
          current.seconds += seconds;
          current.operators++;
        } else {
          times.set(type, { type, seconds, operators: 1 });
        }
      }
    }

    for (const field of flattenStatistics(parseCustomStatistics(operator))) {
      const { value, quantity } = field;
      if (!isNumericValue(value) || (typeof value === 'number' && !Number.isFinite(value))) {
        continue;
      }
      const key = JSON.stringify([field.key, quantity]);
      const current = leaders.get(key);
      const number = Number(value);
      if (!current) {
        leaders.set(key, {
          key,
          label: statisticFieldLabel(field),
          fieldName: statisticFieldName(field),
          quantity,
          value,
          operator,
          tied: 0,
          minimum: value,
          mean: number,
          numericCount: 1,
          samples: [{ operator, value }],
        });
        continue;
      }
      current.numericCount++;
      current.samples.push({ operator, value });
      const delta = number - current.mean;
      current.mean = Number.isFinite(delta)
        ? current.mean + delta / current.numericCount
        : current.mean * (1 - 1 / current.numericCount) + number / current.numericCount;
      if (value < current.minimum) {
        current.minimum = value;
      }
      if (value > current.value) {
        current.value = value;
        current.operator = operator;
        current.tied = 0;
      } else if (!(value < current.value)) {
        current.tied++;
        if (operator.id < current.operator.id) {
          current.operator = operator;
          current.value = value;
        }
      }
    }
  }

  return {
    operatorTimes,
    typeTimes: [...times.values()].sort(
      (a, b) => b.seconds - a.seconds || a.type.localeCompare(b.type)
    ),
    leaders: [...leaders.values()].sort(
      (a, b) => a.label.localeCompare(b.label) || (a.quantity ?? '').localeCompare(b.quantity ?? '')
    ),
  };
}

export type SummaryEntities = Pick<QueryBundle['entities'], 'operators' | 'plans'>;
const queryWideRanks = new WeakMap<
  SummaryEntities,
  ReturnType<typeof rankOperatorStatistics> & { statisticKeys: ReadonlySet<string> }
>();

export function getQueryWideRanks(entities: SummaryEntities) {
  const cached = queryWideRanks.get(entities);
  if (cached) {
    return cached;
  }
  const result = rankOperatorStatistics(selectSummaryOperators(entities, new Set()));
  const ranks = { ...result, statisticKeys: new Set(result.leaders.map(({ key }) => key)) };
  queryWideRanks.set(entities, ranks);
  return ranks;
}
