// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { describe, expect, it } from 'vite-plus/test';
import {
  EMPTY_OPERATOR_RULE,
  isOperatorRuleEmpty,
  matchOperatorRule,
  type OperatorRule,
  type RuleOperator,
} from './operatorRule';

const op = (
  id: string,
  nodeId: string,
  typeName: string,
  stats: Record<string, number> = {},
  extra: Partial<RuleOperator> = {}
): RuleOperator => ({
  id,
  nodeId,
  name: id,
  typeName,
  plan: 'plan-a',
  worker: 'worker-1',
  stats,
  nodePlan: extra.plan ?? 'plan-a',
  nodeStats: stats,
  ...extra,
});

const rule = (overrides: Partial<OperatorRule>): OperatorRule => ({
  ...EMPTY_OPERATOR_RULE,
  ...overrides,
});

const operators: RuleOperator[] = [
  op('scan-1', 'n1', 'Scan', { rows: 100 }),
  op('scan-2', 'n2', 'Scan', { rows: 900 }, { plan: 'plan-b', worker: 'worker-2' }),
  op('join-1', 'n3', 'Join', { rows: 50 }),
  op('join-2a', 'n4', 'Join', { rows: 10 }, { nodeStats: { rows: 5010 } }),
  op('join-2b', 'n4', 'Join', { rows: 5000 }, { nodeStats: { rows: 5010 } }),
];

describe('isOperatorRuleEmpty', () => {
  it('is true for the empty rule and false once any filter is set', () => {
    expect(isOperatorRuleEmpty(EMPTY_OPERATOR_RULE)).toBe(true);
    expect(isOperatorRuleEmpty(rule({ typeNames: ['Scan'] }))).toBe(false);
  });
});

describe('matchOperatorRule', () => {
  it('matches nothing for an empty rule', () => {
    const result = matchOperatorRule(EMPTY_OPERATOR_RULE, operators);
    expect(result.nodeIds.size).toBe(0);
  });

  it('filters by operator type case-insensitively, ORing values', () => {
    const result = matchOperatorRule(rule({ typeNames: ['scan'] }), operators);
    expect(result.nodeIds).toEqual(new Set(['n1', 'n2']));
  });

  it('filters by plan and worker, ANDed with other fields', () => {
    expect(matchOperatorRule(rule({ plans: ['plan-b'] }), operators).nodeIds).toEqual(
      new Set(['n2'])
    );
    expect(matchOperatorRule(rule({ workers: ['worker-2'] }), operators).nodeIds).toEqual(
      new Set(['n2'])
    );
    expect(
      matchOperatorRule(rule({ typeNames: ['Join'], plans: ['plan-b'] }), operators).nodeIds.size
    ).toBe(0);
  });

  it('searches name with comma as OR and space as AND', () => {
    const named = [
      op('hash join', 'a', 'Join'),
      op('hash agg', 'b', 'Agg'),
      op('sort', 'c', 'Sort'),
    ];
    expect(matchOperatorRule(rule({ search: 'hash' }), named).nodeIds).toEqual(new Set(['a', 'b']));
    expect(matchOperatorRule(rule({ search: 'hash join' }), named).nodeIds).toEqual(new Set(['a']));
    expect(matchOperatorRule(rule({ search: 'sort, agg' }), named).nodeIds).toEqual(
      new Set(['b', 'c'])
    );
  });

  it('applies absolute greater-than and less-than conditions', () => {
    const gt = rule({ statConditions: [{ field: 'rows', mode: 'gt', value: 80 }] });
    expect(matchOperatorRule(gt, operators).nodeIds).toEqual(new Set(['n1', 'n2', 'n4']));
    const lt = rule({ statConditions: [{ field: 'rows', mode: 'lt', value: 60 }] });
    expect(matchOperatorRule(lt, operators).nodeIds).toEqual(new Set(['n3', 'n4']));
  });

  it('selects the top N operators of each plan by a statistic', () => {
    // plan-a ranks join-2b (5000) and scan-1 (100); plan-b has only scan-2.
    const top = rule({ statConditions: [{ field: 'rows', mode: 'topN', value: 2 }] });
    expect(matchOperatorRule(top, operators).nodeIds).toEqual(new Set(['n4', 'n1', 'n2']));
  });

  it('ranks a rolled-up node by the sum of its operators, not by one operator', () => {
    // Node L sums to 300 from three operators of 100; node M has one operator of 200.
    const rolled = [
      op('l1', 'L', 'Join', { rows: 100 }, { plan: 'logical', nodeStats: { rows: 300 } }),
      op(
        'l2',
        'L',
        'Join',
        { rows: 100 },
        { plan: 'physical-1', nodePlan: 'logical', nodeStats: { rows: 300 } }
      ),
      op(
        'l3',
        'L',
        'Join',
        { rows: 100 },
        { plan: 'physical-2', nodePlan: 'logical', nodeStats: { rows: 300 } }
      ),
      op('m1', 'M', 'Scan', { rows: 200 }, { plan: 'logical', nodeStats: { rows: 200 } }),
    ];
    const top = rule({ statConditions: [{ field: 'rows', mode: 'topN', value: 1 }] });
    expect(matchOperatorRule(top, rolled).nodeIds).toEqual(new Set(['L']));
  });

  it('ranks each plan separately and counts a shared operator once per node', () => {
    // The same physical operator `p` sits in its physical node and in a logical node.
    const shared = [
      op('p', 'phys', 'Scan', { rows: 10 }, { plan: 'physical', nodeStats: { rows: 10 } }),
      op('q', 'phys-2', 'Scan', { rows: 5 }, { plan: 'physical', nodeStats: { rows: 5 } }),
      op(
        'p',
        'log',
        'Scan',
        { rows: 10 },
        { plan: 'physical', nodePlan: 'logical', nodeStats: { rows: 10 } }
      ),
    ];
    const top = rule({ statConditions: [{ field: 'rows', mode: 'topN', value: 1 }] });
    expect(matchOperatorRule(top, shared).nodeIds).toEqual(new Set(['phys', 'log']));
  });

  it('does not let a winning node select a shared operator in a losing node', () => {
    // `p` sits in physical node P and in logical node L. P wins its plan and M wins the
    // logical plan, so L must not be selected just because its operator also won in P.
    const shared = [
      op('p', 'P', 'Scan', { rows: 10 }, { plan: 'physical', nodeStats: { rows: 10 } }),
      op(
        'p',
        'L',
        'Scan',
        { rows: 10 },
        { plan: 'physical', nodePlan: 'logical', nodeStats: { rows: 10 } }
      ),
      op('q', 'M', 'Scan', { rows: 20 }, { plan: 'logical', nodeStats: { rows: 20 } }),
    ];
    const top = rule({ statConditions: [{ field: 'rows', mode: 'topN', value: 1 }] });
    expect(matchOperatorRule(top, shared).nodeIds).toEqual(new Set(['P', 'M']));
  });

  it('does not count a shared operator twice when taking the type median', () => {
    // Unique Scan values are [10, 20, 30] with median 20. Counting the shared 10 twice would
    // give [10, 10, 20, 30], a median of 15, and wrongly let the 20 operator through.
    const dup = [
      op('a', 'n1', 'Scan', { rows: 10 }),
      op('a', 'n1-logical', 'Scan', { rows: 10 }, { nodePlan: 'logical' }),
      op('b', 'n2', 'Scan', { rows: 20 }),
      op('c', 'n3', 'Scan', { rows: 30 }),
    ];
    const above = rule({ statConditions: [{ field: 'rows', mode: 'aboveMedian', value: 1 }] });
    expect(matchOperatorRule(above, dup).nodeIds).toEqual(new Set(['n3']));
  });

  it('selects operators above a multiple of their type median', () => {
    // Join median of [50, 10, 5000] is 50; Scan median of [100, 900] is 500.
    const above = rule({ statConditions: [{ field: 'rows', mode: 'aboveMedian', value: 1.5 }] });
    expect(matchOperatorRule(above, operators).nodeIds).toEqual(new Set(['n2', 'n4']));
  });

  it('ranks top N only among operators that pass the other filters', () => {
    // The top operator of plan-a is a Join, but the rule asks for the top Scan of each plan.
    const topScan = rule({
      typeNames: ['Scan'],
      statConditions: [{ field: 'rows', mode: 'topN', value: 1 }],
    });
    expect(matchOperatorRule(topScan, operators).nodeIds).toEqual(new Set(['n1', 'n2']));
  });

  it('ranks top N only among operators that pass the other statistic conditions', () => {
    // The overall top operator (900) fails `lt 600`, so the top 1 is taken from the rest.
    const ranked = [
      op('a', 'n-a', 'Scan', { rows: 500 }),
      op('b', 'n-b', 'Scan', { rows: 100 }),
      op('c', 'n-c', 'Join', { rows: 900 }),
    ];
    const combined = rule({
      statConditions: [
        { field: 'rows', mode: 'lt', value: 600 },
        { field: 'rows', mode: 'topN', value: 1 },
      ],
    });
    expect(matchOperatorRule(combined, ranked).nodeIds).toEqual(new Set(['n-a']));
  });

  it('gives each Top N place to an operator that passes the statistic filters', () => {
    // A is the highest by rows but has no cpu, so B and C fill the two places.
    const ranked = [
      op('a', 'n-a', 'Scan', { rows: 100, cpu: 0 }),
      op('b', 'n-b', 'Scan', { rows: 90, cpu: 100 }),
      op('c', 'n-c', 'Scan', { rows: 80, cpu: 100 }),
    ];
    const combined = rule({
      statConditions: [
        { field: 'rows', mode: 'topN', value: 2 },
        { field: 'cpu', mode: 'gt', value: 50 },
      ],
    });
    expect(matchOperatorRule(combined, ranked).nodeIds).toEqual(new Set(['n-b', 'n-c']));
  });

  it('keeps the type median computed over the whole query when filters are set', () => {
    // Scan median over the whole query is 500, so scan-2 (900) is above it.
    // A median taken from the filtered set alone would be 900 and match nothing.
    const above = rule({
      plans: ['plan-b'],
      statConditions: [{ field: 'rows', mode: 'aboveMedian', value: 1 }],
    });
    expect(matchOperatorRule(above, operators).nodeIds).toEqual(new Set(['n2']));
  });

  it('ignores operators missing the statistic', () => {
    const withMissing = [...operators, op('bare', 'n5', 'Scan')];
    const gt = rule({ statConditions: [{ field: 'rows', mode: 'gt', value: 0 }] });
    expect(matchOperatorRule(gt, withMissing).nodeIds.has('n5')).toBe(false);
  });

  it('selects a rolled-up node when any operator matches', () => {
    const gt = rule({ statConditions: [{ field: 'rows', mode: 'gt', value: 1000 }] });
    const result = matchOperatorRule(gt, operators);
    expect(result.nodeIds).toEqual(new Set(['n4']));
  });
});
