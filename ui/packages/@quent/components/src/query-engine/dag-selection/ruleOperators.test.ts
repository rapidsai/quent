// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { describe, expect, it } from 'vite-plus/test';
import type { StatisticField } from '@quent/utils';
import { makeDagNode } from '../../test-utils/makeDagNode';
import { nodesToRuleOperators } from './ruleOperators';

const field = (key: string, value: StatisticField['value']): StatisticField => ({
  key,
  value,
  path: [[key, 0]],
});

const rolledUpNode = makeDagNode('node-1', {
  type: 'join',
  metadata: {
    rawNode: { id: 'op-a', operator_type_name: 'Join', instance_name: 'join A', plan_id: 'p1' },
    operatorStatistics: { statistics: [], fields: [] },
    relatedOperators: [
      { id: 'op-b', operator_type_name: 'Join', instance_name: 'join B', plan_id: 'p1' },
      { id: 'op-c', operator_type_name: 'Join', instance_name: 'join C', plan_id: 'p1' },
    ],
    relatedOperatorStatistics: [
      { statistics: [], fields: [field('rows', 10), field('label', 'x')] },
      { statistics: [], fields: [field('rows', BigInt(20))] },
    ],
    operatorPlanLabels: { 'op-a': 'Plan 1', 'op-b': 'Plan 1', 'op-c': 'Plan 1' },
    operatorWorkerLabels: { 'op-b': 'Worker 1' },
  },
});

const plainNode = makeDagNode('node-2', {
  type: 'scan',
  metadata: {
    rawNode: { id: 'node-2', operator_type_name: 'Scan', instance_name: 'scan', plan_id: 'p1' },
    operatorStatistics: { statistics: [], fields: [field('rows', 7)] },
  },
});

describe('nodesToRuleOperators', () => {
  it('emits the root operator followed by its related operators', () => {
    const result = nodesToRuleOperators([rolledUpNode]);
    expect(result.map(operator => operator.id)).toEqual(['op-a', 'op-b', 'op-c']);
    expect(result.every(operator => operator.nodeId === 'node-1')).toBe(true);
  });

  it('keeps only numeric statistics and converts bigint values', () => {
    const [root, first, second] = nodesToRuleOperators([rolledUpNode]);
    expect(root.stats).toEqual({});
    expect(first.stats).toEqual({ rows: 10 });
    expect(second.stats).toEqual({ rows: 20 });
  });

  it('uses plan and worker labels, falling back to the raw plan id', () => {
    const [, first, second] = nodesToRuleOperators([rolledUpNode]);
    expect(first).toMatchObject({ plan: 'Plan 1', worker: 'Worker 1', typeName: 'Join' });
    expect(second.worker).toBeUndefined();
    expect(nodesToRuleOperators([plainNode])[0].plan).toBe('p1');
  });

  it('gives every operator of a rolled-up node the node plan and summed statistics', () => {
    const result = nodesToRuleOperators([rolledUpNode]);
    expect(result.map(operator => operator.nodePlan)).toEqual(['p1', 'p1', 'p1']);
    expect(result.map(operator => operator.nodeStats)).toEqual([
      { rows: 30 },
      { rows: 30 },
      { rows: 30 },
    ]);
  });

  it('matches a rule on root-only values such as the node name', () => {
    const [root] = nodesToRuleOperators([rolledUpNode]);
    expect(root).toMatchObject({ id: 'op-a', name: 'join A', typeName: 'Join', plan: 'Plan 1' });
  });

  it('prefers the node own statistics over a sum', () => {
    const [only] = nodesToRuleOperators([plainNode]);
    expect(only.nodeStats).toEqual({ rows: 7 });
  });

  it('treats a node without related operators as a single operator', () => {
    const [only] = nodesToRuleOperators([plainNode]);
    expect(only).toMatchObject({
      id: 'node-2',
      nodeId: 'node-2',
      name: 'scan',
      stats: { rows: 7 },
    });
  });

  it('skips nodes without operator metadata', () => {
    expect(nodesToRuleOperators([makeDagNode('x')])).toEqual([]);
  });
});
