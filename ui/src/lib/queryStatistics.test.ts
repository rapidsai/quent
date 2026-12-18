// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { Operator } from '@quent/utils';
import { describe, expect, it } from 'vite-plus/test';
import {
  operatorTypeShareBreakdown,
  rankOperatorStatistics,
  selectSummaryOperators,
} from './queryStatistics';

function operator(id: string, fields: Partial<Operator> = {}): Operator {
  return {
    id,
    plan_id: null,
    parent_operator_ids: [],
    instance_name: id,
    operator_type_name: 'Scan',
    custom_attributes: [],
    active_span: null,
    statistics: null,
    ...fields,
  };
}

describe('operatorTypeShareBreakdown', () => {
  it('combines operators of the same type and includes untyped operators', () => {
    const { operatorTimes } = rankOperatorStatistics([
      operator('small', { active_span: { start: 0, end: 1 } }),
      operator('medium', { active_span: { start: 0, end: 2 } }),
      operator('large', { operator_type_name: 'Join', active_span: { start: 0, end: 4 } }),
      operator('untyped', { operator_type_name: null, active_span: { start: 0, end: 1 } }),
      operator('zero', { active_span: { start: 0, end: 0 } }),
      operator('unrecorded'),
    ]);
    const { total, slices } = operatorTypeShareBreakdown(operatorTimes);

    expect(total).toBe(8);
    expect(slices).toEqual([
      { type: 'Join', value: 4, share: 0.5 },
      { type: 'Scan', value: 3, share: 0.375 },
      { type: null, value: 1, share: 0.125 },
    ]);
  });

  it('sums signed magnitudes within a type and keeps shares finite if totals overflow', () => {
    const { slices, signed } = operatorTypeShareBreakdown([
      { operator: operator('negative'), value: -Number.MAX_VALUE },
      { operator: operator('positive'), value: Number.MAX_VALUE },
      { operator: operator('join', { operator_type_name: 'Join' }), value: Number.MAX_VALUE },
    ]);
    expect(signed).toBe(true);
    expect(slices).toEqual([
      { type: 'Scan', value: Infinity, share: 2 / 3 },
      { type: 'Join', value: Number.MAX_VALUE, share: 1 / 3 },
    ]);
    expect(operatorTypeShareBreakdown([{ operator: operator('zero'), value: 0 }]).slices).toEqual(
      []
    );
  });

  it('preserves exact integer totals for bigint reports', () => {
    const { slices, total } = operatorTypeShareBreakdown([
      { operator: operator('a'), value: 9_007_199_254_740_993n },
      { operator: operator('b'), value: 2n },
    ]);
    expect(slices).toEqual([{ type: 'Scan', value: 9_007_199_254_740_995n, share: 1 }]);
    expect(total).toBe(9_007_199_254_740_995n);
  });
});

describe('rankOperatorStatistics', () => {
  it('does not count a logical operator alongside its physical implementation', () => {
    const span = { start: 0, end: 4 };
    const logical = operator('logical', { plan_id: 'logical', active_span: span });
    const physical = operator('physical', {
      plan_id: 'physical',
      parent_operator_ids: ['logical'],
      active_span: span,
    });
    const entities = {
      operators: { logical, physical },
      plans: {
        logical: {
          id: 'logical',
          instance_name: 'Logical',
          parent: null,
          worker_id: null,
          edges: [],
        },
        physical: {
          id: 'physical',
          instance_name: 'Physical',
          parent: 'logical',
          worker_id: 'worker',
          edges: [],
        },
      },
    };
    expect(rankOperatorStatistics(selectSummaryOperators(entities, new Set())).typeTimes).toEqual([
      { type: 'Scan', seconds: 4, operators: 1 },
    ]);
    expect(selectSummaryOperators(entities, new Set(['logical', 'physical']))).toEqual([physical]);
    expect(selectSummaryOperators(entities, new Set(['logical']))).toEqual([logical]);
  });

  it('sums recorded active spans by operator type, including overlapping spans', () => {
    const ranking = rankOperatorStatistics([
      operator('a', { active_span: { start: 0, end: 4 } }),
      operator('b', { active_span: { start: 1, end: 3 } }),
      operator('c', { operator_type_name: 'Join', active_span: { start: 0, end: 5 } }),
      operator('d', { operator_type_name: 'Invalid', active_span: { start: 2, end: 1 } }),
      operator('e', { operator_type_name: 'Missing' }),
    ]);

    expect(ranking.typeTimes).toEqual([
      { type: 'Scan', seconds: 6, operators: 2 },
      { type: 'Join', seconds: 5, operators: 1 },
    ]);
  });

  it('ranks numeric scalar fields separately by path and quantity, with exact integer ties', () => {
    const withStats = (id: string, stats: NonNullable<Operator['statistics']>) =>
      operator(id, { statistics: stats });
    const big = 9_007_199_254_740_993n;
    const ranking = rankOperatorStatistics([
      withStats('rounded', {
        custom_statistics: [
          {
            value: { key: 'profile', value: [{ key: 'count', value: Number(big) }] },
            quantity: null,
          },
          { value: { key: 'label', value: 'text' }, quantity: null },
          { value: { key: 'sample', value: [20, 30] }, quantity: null },
          { value: { key: 'bad', value: Infinity }, quantity: null },
          { value: { key: 'size', value: 42 }, quantity: 'bytes' },
        ],
      }),
      ...['z', 'a'].map(id =>
        withStats(id, {
          custom_statistics: [
            { value: { key: 'profile', value: [{ key: 'count', value: big }] }, quantity: null },
            { value: { key: 'size', value: 100 }, quantity: 'rows' },
          ],
        })
      ),
    ]);

    expect(
      ranking.leaders.map(({ label, quantity, operator, value, tied }) => ({
        label,
        quantity,
        id: operator.id,
        value,
        tied,
      }))
    ).toEqual([
      { label: 'profile › count', quantity: undefined, id: 'a', value: big, tied: 1 },
      { label: 'size', quantity: 'bytes', id: 'rounded', value: 42, tied: 0 },
      { label: 'size', quantity: 'rows', id: 'a', value: 100, tied: 1 },
    ]);
    expect(ranking.leaders).toMatchObject([
      { minimum: Number(big), numericCount: 3 },
      { minimum: 42, mean: 42, numericCount: 1 },
      { minimum: 100, mean: 100, numericCount: 2 },
    ]);
    expect(ranking.leaders.map(field => field.samples.map(sample => sample.operator.id))).toEqual([
      ['rounded', 'z', 'a'],
      ['rounded'],
      ['z', 'a'],
    ]);
  });

  it('summarizes only finite numeric reports, including zero and negative values', () => {
    const values = [0, -3, 9, null, 'missing', NaN, Infinity];
    const { leaders } = rankOperatorStatistics(
      values.map((value, index) =>
        operator(String(index), {
          statistics: { custom_statistics: [{ value: { key: 'score', value }, quantity: null }] },
        })
      )
    );

    expect(leaders).toMatchObject([
      { label: 'score', value: 9, minimum: -3, mean: 2, numericCount: 3 },
    ]);
  });

  it('keeps the average finite for finite reports at opposite numeric extremes', () => {
    const { leaders } = rankOperatorStatistics(
      [Number.MAX_VALUE, -Number.MAX_VALUE].map((value, index) =>
        operator(String(index), {
          statistics: { custom_statistics: [{ value: { key: 'score', value }, quantity: null }] },
        })
      )
    );

    expect(leaders[0].mean).toBe(0);
  });
});
