// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { Query } from '@quent/utils';
import { describe, expect, it } from 'vitest';
import { rankQueryRegressions } from './regressionRank';

function query(
  id: string,
  start: number | null,
  completed: number | null,
  attributes: Record<string, string> = {}
): Query {
  return {
    id,
    instance_name: id,
    custom_attributes: Object.entries(attributes).map(([key, value]) => ({
      key,
      value: { String: value },
    })),
    start_unix_ns: start === null ? null : BigInt(start),
    planning_s: 0,
    executing_s: 0,
    completed_s: completed,
  };
}

describe('rankQueryRegressions', () => {
  it('groups sequence executions and ranks hot positive regression shares', () => {
    const result = rankQueryRegressions(
      [
        query('b-a-warm', 1, 10),
        query('b-a-hot-1', 2, 2),
        query('b-a-hot-2', 3, 2),
        query('b-b-warm', 4, 10),
        query('b-b-hot-1', 5, 5),
        query('b-b-hot-2', 6, 5),
      ],
      [
        query('c-a-warm', 1, 10),
        query('c-a-hot-1', 2, 4),
        query('c-a-hot-2', 3, 4),
        query('c-b-warm', 4, 10),
        query('c-b-hot-1', 5, 6),
        query('c-b-hot-2', 6, 5),
      ],
      { mode: 'sequence', executionsPerQuery: 3, warmupCount: 1 },
      'hot'
    );

    expect(result.groups.map(group => group.alignmentKey)).toEqual(['sequence:1', 'sequence:2']);
    expect(result.groups.map(group => group.deltaSeconds)).toEqual([4, 1]);
    expect(result.groups.map(group => group.shareOfPositiveRegression)).toEqual([0.8, 0.2]);
    expect(result.groups[0]!.executions.map(execution => execution.iterationClass)).toEqual([
      'warmup',
      'hot',
      'hot',
    ]);
    expect(result.warmup.deltaSeconds).toBe(0);
    expect(result.hot.deltaSeconds).toBe(5);
    expect(result.all.deltaSeconds).toBe(5);
  });

  it('aligns repeated executions by custom attributes and recorded start order', () => {
    const result = rankQueryRegressions(
      [
        query('b-q2-hot', 4, 2, { workload: 'q2' }),
        query('b-q1-hot', 2, 1, { workload: 'q1' }),
        query('b-q1-warm', 1, 8, { workload: 'q1' }),
        query('b-q2-warm', 3, 9, { workload: 'q2' }),
      ],
      [
        query('c-q2-hot', 4, 3, { workload: 'q2' }),
        query('c-q1-hot', 2, 4, { workload: 'q1' }),
        query('c-q1-warm', 1, 8, { workload: 'q1' }),
        query('c-q2-warm', 3, 9, { workload: 'q2' }),
      ],
      { mode: 'attribute', keys: ['workload'], warmupCount: 1 },
      'hot'
    );

    expect(result.groups.map(group => [group.alignmentKey, group.deltaSeconds])).toEqual([
      ['workload={String:"q1"}', 3],
      ['workload={String:"q2"}', 1],
    ]);
    expect(result.groups[0]!.executions.map(execution => execution.baseline.id)).toEqual([
      'b-q1-warm',
      'b-q1-hot',
    ]);
  });

  it('reports missing attributes, incomplete chunks, and missing durations as unmatched', () => {
    const attributeResult = rankQueryRegressions(
      [query('baseline-missing-key', 1, 1)],
      [query('candidate-only', 1, 1, { workload: 'q1' })],
      { mode: 'attribute', keys: ['workload'], warmupCount: 0 }
    );
    expect(attributeResult.unmatchedBaseline.map(item => item.id)).toEqual([
      'baseline-missing-key',
    ]);
    expect(attributeResult.unmatchedCandidate.map(item => item.id)).toEqual(['candidate-only']);

    const sequenceResult = rankQueryRegressions(
      [query('b-good', 1, 1), query('b-missing-duration', 2, null), query('b-tail', 3, 1)],
      [query('c-good', 1, 1), query('c-good-2', 2, 1)],
      { mode: 'sequence', executionsPerQuery: 2, warmupCount: 0 }
    );
    expect(sequenceResult.unmatchedBaseline.map(item => item.id)).toEqual([
      'b-tail',
      'b-missing-duration',
    ]);
    expect(sequenceResult.unmatchedCandidate.map(item => item.id)).toEqual(['c-good-2']);
  });

  it('rejects invalid alignment contracts', () => {
    expect(() =>
      rankQueryRegressions([], [], {
        mode: 'sequence',
        executionsPerQuery: 1,
        warmupCount: 1,
      })
    ).toThrow('greater than warmupCount');
    expect(() =>
      rankQueryRegressions([], [], { mode: 'attribute', keys: [], warmupCount: 0 })
    ).toThrow('requires at least one key');
  });

  it('reports records without a unique recorded order as ambiguous without shifting pairs', () => {
    const sequenceResult = rankQueryRegressions(
      [query('b-duplicate-1', 1, 1), query('b-duplicate-2', 1, 1), query('b-later', 3, 1)],
      [query('c-first', 1, 1), query('c-second', 2, 1), query('c-third', 3, 1)],
      { mode: 'sequence', executionsPerQuery: 1, warmupCount: 0 }
    );

    expect(sequenceResult.ambiguousBaseline.map(item => item.id)).toEqual([
      'b-duplicate-1',
      'b-duplicate-2',
    ]);
    expect(sequenceResult.unmatchedBaseline.map(item => item.id)).toEqual(['b-later']);
    expect(sequenceResult.unmatchedCandidate.map(item => item.id)).toEqual([
      'c-first',
      'c-second',
      'c-third',
    ]);
    expect(sequenceResult.groups).toEqual([]);

    const attributeResult = rankQueryRegressions(
      [
        query('b-ambig-1', 1, 1, { workload: 'q1' }),
        query('b-ambig-2', 1, 1, { workload: 'q1' }),
        query('b-ambig-3', 3, 2, { workload: 'q1' }),
        query('b-clean', 1, 1, { workload: 'q2' }),
      ],
      [
        query('c-ambig-1', 1, 1, { workload: 'q1' }),
        query('c-ambig-2', 2, 5, { workload: 'q1' }),
        query('c-clean', 1, 4, { workload: 'q2' }),
      ],
      { mode: 'attribute', keys: ['workload'], warmupCount: 0 }
    );

    expect(attributeResult.groups.map(group => [group.alignmentKey, group.deltaSeconds])).toEqual([
      ['workload={String:"q2"}', 3],
    ]);
    expect(attributeResult.ambiguousBaseline.map(item => item.id)).toEqual([
      'b-ambig-1',
      'b-ambig-2',
    ]);
    expect(attributeResult.unmatchedBaseline.map(item => item.id)).toEqual(['b-ambig-3']);
    expect(attributeResult.unmatchedCandidate.map(item => item.id)).toEqual([
      'c-ambig-1',
      'c-ambig-2',
    ]);
  });
});
