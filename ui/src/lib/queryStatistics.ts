// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { parseCustomStatistics } from '@quent/components';
import {
  flattenStatistics,
  isNumericValue,
  statisticFieldLabel,
  statisticFieldName,
  type Operator,
} from '@quent/utils';

export interface OperatorTypeTime {
  type: string;
  seconds: number;
  operators: number;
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
}

export function rankOperatorStatistics(operators: Iterable<Operator>) {
  const times = new Map<string, OperatorTypeTime>();
  const leaders = new Map<string, OperatorStatisticLeader>();

  for (const operator of operators) {
    const type = operator.operator_type_name ?? 'Unknown type';
    const span = operator.active_span;
    if (span) {
      const seconds = span.end - span.start;
      if (Number.isFinite(seconds) && seconds >= 0) {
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
        });
        continue;
      }
      current.numericCount++;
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
    typeTimes: [...times.values()].sort(
      (a, b) => b.seconds - a.seconds || a.type.localeCompare(b.type)
    ),
    leaders: [...leaders.values()].sort(
      (a, b) => a.label.localeCompare(b.label) || (a.quantity ?? '').localeCompare(b.quantity ?? '')
    ),
  };
}
