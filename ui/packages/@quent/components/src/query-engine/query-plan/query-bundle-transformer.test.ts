// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { describe, it, expect } from 'vite-plus/test';
import type {
  EntityRef,
  Operator,
  Plan,
  PlanTree,
  Port,
  QueryBundle,
  Worker,
} from '@quent/utils/query-engine';
import {
  getAllPlanNodes,
  getPlanDAG,
  getSelectedOperatorCountsByPlan,
  getTreeData,
  validateQueryBundle,
} from './query-bundle-transformer';

// ---- Helpers ---------------------------------------------------------------

function makePlan(
  id: string,
  opts: { instanceName?: string | null; edges?: Plan['edges']; workerId?: string | null } = {}
): Plan {
  return {
    id,
    instance_name: opts.instanceName ?? null,
    parent: null,
    worker_id: opts.workerId ?? null,
    edges: opts.edges ?? [],
  };
}

function makeWorker(id: string, instanceName: string | null = null): Worker {
  return {
    id,
    parent_engine_id: null,
    instance_name: instanceName,
    start_unix_ns: null,
    end_unix_ns: null,
  };
}

function makeOperator(
  id: string,
  opts: {
    typeName?: string | null;
    instanceName?: string | null;
    planId?: string | null;
    parentOperatorIds?: string[];
  } = {}
): Operator {
  return {
    id,
    plan_id: opts.planId ?? null,
    parent_operator_ids: opts.parentOperatorIds ?? [],
    instance_name: opts.instanceName ?? null,
    operator_type_name: opts.typeName ?? null,
    custom_attributes: [],
    statistics: null,
    active_span: null,
  };
}

function makePort(id: string, operatorId: string | null): Port {
  return { id, operator_id: operatorId, instance_name: null, statistics: null };
}

function makePlanTree(
  id: string,
  worker: string | null = null,
  children: PlanTree[] = []
): PlanTree {
  return { id, worker, children };
}

function makeBundle(
  plans: Record<string, Plan | undefined>,
  opts: {
    operators?: Record<string, Operator | undefined>;
    ports?: Record<string, Port | undefined>;
    workers?: Record<string, Worker | undefined>;
    planTree?: PlanTree;
  } = {}
): QueryBundle<EntityRef> {
  return {
    entities: {
      plans,
      operators: opts.operators ?? {},
      ports: opts.ports ?? {},
      workers: opts.workers ?? {},
    },
    plan_tree: opts.planTree ?? makePlanTree(Object.keys(plans)[0] ?? 'p1'),
  } as unknown as QueryBundle<EntityRef>;
}

// ---- validateQueryBundle ---------------------------------------------------

describe('validateQueryBundle', () => {
  it('returns true for a valid bundle with at least one plan', () => {
    const bundle = makeBundle({ p1: makePlan('p1') });
    expect(validateQueryBundle(bundle)).toBe(true);
  });

  it('returns false for null', () => {
    expect(validateQueryBundle(null as unknown as QueryBundle<EntityRef>)).toBe(false);
  });

  it('returns false for a bundle with an empty plans object', () => {
    const bundle = makeBundle({});
    expect(validateQueryBundle(bundle)).toBe(false);
  });

  it('returns true when there are multiple plans', () => {
    const bundle = makeBundle({ p1: makePlan('p1'), p2: makePlan('p2') });
    expect(validateQueryBundle(bundle)).toBe(true);
  });
});

// ---- getTreeData -----------------------------------------------------------

describe('getTreeData', () => {
  it('throws for an invalid bundle', () => {
    expect(() => getTreeData(null as unknown as QueryBundle<EntityRef>)).toThrow(
      'Invalid QueryBundle format'
    );
  });

  it('returns an array of length 1', () => {
    const bundle = makeBundle({ p1: makePlan('p1') }, { planTree: makePlanTree('p1') });
    expect(getTreeData(bundle)).toHaveLength(1);
  });

  it('sets id to the plan_tree id', () => {
    const bundle = makeBundle({ p1: makePlan('p1') }, { planTree: makePlanTree('p1') });
    expect(getTreeData(bundle)[0]!.id).toBe('p1');
  });

  it('sets name to "Query Plan: <id>"', () => {
    const bundle = makeBundle({ p1: makePlan('p1') }, { planTree: makePlanTree('p1') });
    expect(getTreeData(bundle)[0]!.name).toBe('Query Plan: p1');
  });

  it('sets queryId to the plan_tree id', () => {
    const bundle = makeBundle({ p1: makePlan('p1') }, { planTree: makePlanTree('p1') });
    expect(getTreeData(bundle)[0]!.queryId).toBe('p1');
  });

  it('sets workerId from plan_tree.worker', () => {
    const bundle = makeBundle({ p1: makePlan('p1') }, { planTree: makePlanTree('p1', 'worker-7') });
    expect(getTreeData(bundle)[0]!.workerId).toBe('worker-7');
  });

  it('sets workerName from the referenced worker entity', () => {
    const bundle = makeBundle(
      { p1: makePlan('p1') },
      {
        planTree: makePlanTree('p1', 'worker-7'),
        workers: { 'worker-7': makeWorker('worker-7', 'GPU Worker 7') },
      }
    );
    expect(getTreeData(bundle)[0]!.workerName).toBe('GPU Worker 7');
  });

  it('sets workerId to undefined when plan_tree.worker is null', () => {
    const bundle = makeBundle({ p1: makePlan('p1') }, { planTree: makePlanTree('p1', null) });
    expect(getTreeData(bundle)[0]!.workerId).toBeUndefined();
  });

  it('sets planType from the matching plan instance_name', () => {
    const bundle = makeBundle(
      { p1: makePlan('p1', { instanceName: 'HashJoin' }) },
      { planTree: makePlanTree('p1') }
    );
    expect(getTreeData(bundle)[0]!.planType).toBe('HashJoin');
  });

  it('sets planType to undefined when instance_name is null', () => {
    const bundle = makeBundle(
      { p1: makePlan('p1', { instanceName: null }) },
      { planTree: makePlanTree('p1') }
    );
    expect(getTreeData(bundle)[0]!.planType).toBeUndefined();
  });

  it('sets className to "rounded-none"', () => {
    const bundle = makeBundle({ p1: makePlan('p1') }, { planTree: makePlanTree('p1') });
    expect(getTreeData(bundle)[0]!.className).toBe('rounded-none');
  });

  it('sets children to undefined when plan_tree has no children', () => {
    const bundle = makeBundle({ p1: makePlan('p1') }, { planTree: makePlanTree('p1', null, []) });
    expect(getTreeData(bundle)[0]!.children).toBeUndefined();
  });

  it('recursively maps children', () => {
    const childTree = makePlanTree('p2', 'worker-2');
    const rootTree = makePlanTree('p1', null, [childTree]);
    const bundle = makeBundle(
      { p1: makePlan('p1'), p2: makePlan('p2', { instanceName: 'Merge' }) },
      { planTree: rootTree }
    );
    const root = getTreeData(bundle)[0]!;
    expect(root.children).toHaveLength(1);
    const child = root.children![0]!;
    expect(child.id).toBe('p2');
    expect(child.name).toBe('Query Plan: p2');
    expect(child.workerId).toBe('worker-2');
    expect(child.planType).toBe('Merge');
  });
});

// ---- getSelectedOperatorCountsByPlan --------------------------------------

describe('getSelectedOperatorCountsByPlan', () => {
  it('counts selected operators by their owning plan', () => {
    const bundle = makeBundle(
      { p1: makePlan('p1'), p2: makePlan('p2') },
      {
        operators: {
          'op-1': makeOperator('op-1', { planId: 'p1' }),
          'op-2': makeOperator('op-2', { planId: 'p1' }),
          'op-3': makeOperator('op-3', { planId: 'p2' }),
          unassigned: makeOperator('unassigned'),
        },
      }
    );

    expect(
      getSelectedOperatorCountsByPlan(
        bundle,
        new Set(['op-1', 'op-2', 'op-3', 'unassigned', 'missing'])
      )
    ).toEqual(
      new Map([
        ['p1', 2],
        ['p2', 1],
      ])
    );
  });
});

// ---- getPlanDAG ------------------------------------------------------------

describe('getAllPlanNodes', () => {
  const twoPlanBundle = () => {
    const operators = {
      a1: makeOperator('a1', { typeName: 'Scan', planId: 'p1' }),
      a2: makeOperator('a2', { typeName: 'Join', planId: 'p1' }),
      b1: makeOperator('b1', { typeName: 'Scan', planId: 'p2' }),
      b2: makeOperator('b2', { typeName: 'Join', planId: 'p2' }),
    };
    const ports = {
      pa1: makePort('pa1', 'a1'),
      pa2: makePort('pa2', 'a2'),
      pb1: makePort('pb1', 'b1'),
      pb2: makePort('pb2', 'b2'),
    };
    const plans = {
      p1: makePlan('p1', { edges: [{ source: 'pa1', target: 'pa2' }] }),
      p2: makePlan('p2', { edges: [{ source: 'pb1', target: 'pb2' }] }),
    };
    return makeBundle(plans, { operators, ports });
  };

  it('returns the nodes of every plan, not only one', () => {
    const ids = getAllPlanNodes(twoPlanBundle()).map(node => node.id);
    expect(ids.sort()).toEqual(['a1', 'a2', 'b1', 'b2']);
  });

  it('lists a node once when several plans reference the same operator', () => {
    const bundle = twoPlanBundle();
    bundle.entities.plans.p2 = makePlan('p2', {
      edges: [
        { source: 'pb1', target: 'pb2' },
        { source: 'pa1', target: 'pb2' },
      ],
    });
    const ids = getAllPlanNodes(bundle).map(node => node.id);
    expect(ids.filter(id => id === 'a1')).toHaveLength(1);
  });

  it('throws for an invalid bundle', () => {
    expect(() => getAllPlanNodes(makeBundle({}))).toThrow('Invalid QueryBundle format');
  });
});

describe('getPlanDAG', () => {
  it('throws for an invalid bundle', () => {
    expect(() => getPlanDAG(null as unknown as QueryBundle<EntityRef>, 'p1')).toThrow(
      'Invalid QueryBundle format'
    );
  });

  it('throws when all plan values are undefined (no usable plans)', () => {
    const bundle = {
      entities: { plans: { placeholder: undefined }, operators: {}, ports: {} },
      plan_tree: makePlanTree('placeholder'),
    } as unknown as QueryBundle<EntityRef>;
    expect(() => getPlanDAG(bundle, 'missing')).toThrow('No plan found for planId:');
  });

  it('returns empty nodes and edges for a plan with no edges', () => {
    const bundle = makeBundle({ p1: makePlan('p1', { edges: [] }) });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes).toHaveLength(0);
    expect(result.edges).toHaveLength(0);
  });

  it('builds a node for each unique operator referenced by edges', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan' });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    op1.statistics = {
      custom_statistics: [
        { value: { key: 'Work', value: [{ key: 'rows', value: 42 }] }, quantity: null },
      ],
    };
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes).toHaveLength(2);
    const ids = result.nodes.map(n => n.id);
    expect(ids).toContain('op1');
    expect(ids).toContain('op2');
    expect(
      result.nodes.find(node => node.id === 'op1')?.metadata?.operatorStatistics
    ).toMatchObject({
      fields: [
        {
          value: 42,
          path: [
            ['Work', 0],
            ['rows', 0],
          ],
        },
      ],
    });
  });

  it('deduplicates nodes when the same operator appears in multiple edges', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan' });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const op3 = makeOperator('op3', { typeName: 'Agg' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const port3 = makePort('port3', 'op2'); // op2 reused as source
    const port4 = makePort('port4', 'op3');
    const plan = makePlan('p1', {
      edges: [
        { source: 'port1', target: 'port2' },
        { source: 'port3', target: 'port4' },
      ],
    });
    const bundle = makeBundle(
      { p1: plan },
      { operators: { op1, op2, op3 }, ports: { port1, port2, port3, port4 } }
    );
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes).toHaveLength(3); // op2 deduplicated
  });

  it('builds edges with id "<source-port>-<target-port>"', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan' });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.edges[0]!.id).toBe('port1-port2');
  });

  it('sets edge type to "smoothstep"', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan' });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.edges[0]!.type).toBe('smoothstep');
  });

  it('sets edge source/target to operator IDs (not port IDs)', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan' });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.edges[0]!.source).toBe('op1');
    expect(result.edges[0]!.target).toBe('op2');
  });

  it('skips edges where the source port is missing from the bundle', () => {
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port2 = makePort('port2', 'op2');
    // port1 is intentionally absent
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op2 }, ports: { port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes).toHaveLength(0);
    expect(result.edges).toHaveLength(0);
  });

  it('skips edges where a port has no operator_id', () => {
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', null); // no linked operator
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes).toHaveLength(0);
    expect(result.edges).toHaveLength(0);
  });

  it('uses instance_name as node label when set', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan', instanceName: 'ScanAlias' });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes.find(n => n.id === 'op1')!.label).toBe('ScanAlias');
  });

  it('falls back to operator_type_name as label when instance_name is null', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan', instanceName: null });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes.find(n => n.id === 'op1')!.label).toBe('Scan');
  });

  it('falls back to "Node" as label when both instance_name and operator_type_name are null', () => {
    const op1 = makeOperator('op1', { typeName: null, instanceName: null });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes.find(n => n.id === 'op1')!.label).toBe('Node');
  });

  it('sets node type to lowercased operator_type_name', () => {
    const op1 = makeOperator('op1', { typeName: 'HashJoin' });
    const op2 = makeOperator('op2', { typeName: 'Scan' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes.find(n => n.id === 'op1')!.type).toBe('hashjoin');
  });

  it('falls back to "operator" as type when operator_type_name is null', () => {
    const op1 = makeOperator('op1', { typeName: null });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes.find(n => n.id === 'op1')!.type).toBe('operator');
  });

  it('falls back to plans[0] when planId does not match any plan', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan' });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    // 'no-such-plan' doesn't exist; should fall back to p1
    const result = getPlanDAG(bundle, 'no-such-plan');
    expect(result.nodes).toHaveLength(2);
    expect(result.edges).toHaveLength(1);
  });

  it('attaches the raw operator to node metadata', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan' });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes.find(n => n.id === 'op1')!.metadata!.rawNode).toBe(op1);
  });

  it('attaches the resolved worker label to node metadata', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan', planId: 'p1' });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', {
      instanceName: 'Physical',
      edges: [{ source: 'port1', target: 'port2' }],
      workerId: 'w1',
    });
    const worker = makeWorker('w1', 'drone-1');
    const bundle = makeBundle(
      { p1: plan },
      { operators: { op1, op2 }, ports: { port1, port2 }, workers: { w1: worker } }
    );
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes.find(n => n.id === 'op1')!.metadata!.operatorWorkerLabels).toEqual({
      op1: 'drone-1',
    });
    expect(result.nodes.find(n => n.id === 'op1')!.metadata!.operatorPlanLabels).toEqual({
      op1: 'Physical',
    });
  });

  it('sets the worker label to undefined when the operator has no plan or worker', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan' }); // no planId
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    const plan = makePlan('p1', { edges: [{ source: 'port1', target: 'port2' }] });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes.find(n => n.id === 'op1')!.metadata!.operatorWorkerLabels).toEqual({
      op1: undefined,
    });
    expect(result.nodes.find(n => n.id === 'op1')!.metadata!.operatorPlanLabels).toEqual({
      op1: undefined,
    });
  });

  it('sets the worker label to undefined when the operator has a plan with no matching worker', () => {
    const op1 = makeOperator('op1', { typeName: 'Scan', planId: 'p1' });
    const op2 = makeOperator('op2', { typeName: 'Join' });
    const port1 = makePort('port1', 'op1');
    const port2 = makePort('port2', 'op2');
    // Plan has no worker_id, and no worker is present in the bundle either.
    const plan = makePlan('p1', {
      instanceName: 'Logical',
      edges: [{ source: 'port1', target: 'port2' }],
    });
    const bundle = makeBundle({ p1: plan }, { operators: { op1, op2 }, ports: { port1, port2 } });
    const result = getPlanDAG(bundle, 'p1');
    expect(result.nodes.find(n => n.id === 'op1')!.metadata!.operatorWorkerLabels).toEqual({
      op1: undefined,
    });
    expect(result.nodes.find(n => n.id === 'op1')!.metadata!.operatorPlanLabels).toEqual({
      op1: 'Logical',
    });
  });

  it('attaches worker labels for related operators, keyed by their own id', () => {
    const logical = makeOperator('logical', {
      typeName: 'LogicalJoin',
      planId: 'logical-plan',
    });
    const sibling = makeOperator('sibling', { typeName: 'LogicalScan', planId: 'logical-plan' });
    const physical = makeOperator('physical', {
      typeName: 'HashJoin',
      planId: 'physical-plan',
      parentOperatorIds: ['logical'],
    });
    const logicalPort = makePort('logical-port', 'logical');
    const siblingPort = makePort('sibling-port', 'sibling');
    const logicalPlan = makePlan('logical-plan', {
      edges: [{ source: 'logical-port', target: 'sibling-port' }],
      workerId: 'w-logical',
    });
    const physicalPlan = makePlan('physical-plan', { workerId: 'w-physical' });
    const bundle = makeBundle(
      { 'logical-plan': logicalPlan, 'physical-plan': physicalPlan },
      {
        operators: { logical, sibling, physical },
        ports: { 'logical-port': logicalPort, 'sibling-port': siblingPort },
        workers: {
          'w-logical': makeWorker('w-logical', 'drone-logical'),
          'w-physical': makeWorker('w-physical', 'drone-physical'),
        },
      }
    );

    const result = getPlanDAG(bundle, 'logical-plan');

    expect(result.nodes.find(n => n.id === 'logical')!.metadata!.operatorWorkerLabels).toEqual({
      logical: 'drone-logical',
      physical: 'drone-physical',
    });
  });

  it('attaches related lower-level operator IDs from parent_operator_ids', () => {
    const logical = makeOperator('logical', { typeName: 'LogicalJoin', planId: 'logical-plan' });
    const sibling = makeOperator('sibling', { typeName: 'LogicalScan', planId: 'logical-plan' });
    const physical = makeOperator('physical', {
      typeName: 'HashJoin',
      planId: 'physical-plan',
      parentOperatorIds: ['logical'],
    });
    const logicalPort = makePort('logical-port', 'logical');
    const siblingPort = makePort('sibling-port', 'sibling');
    const logicalPlan = makePlan('logical-plan', {
      edges: [{ source: 'logical-port', target: 'sibling-port' }],
    });
    const physicalPlan = makePlan('physical-plan');
    const bundle = makeBundle(
      { 'logical-plan': logicalPlan, 'physical-plan': physicalPlan },
      {
        operators: { logical, sibling, physical },
        ports: { 'logical-port': logicalPort, 'sibling-port': siblingPort },
      }
    );

    const result = getPlanDAG(bundle, 'logical-plan');

    expect(result.nodes.find(n => n.id === 'logical')!.metadata!.relatedOperatorIds).toEqual([
      'physical',
    ]);
    expect(result.nodes.find(n => n.id === 'logical')!.metadata!.relatedOperators).toEqual([
      physical,
    ]);
  });

  it('sums related operator statistics for higher-level operator details', () => {
    const logical = makeOperator('logical', { typeName: 'LogicalJoin', planId: 'logical-plan' });
    const sibling = makeOperator('sibling', { typeName: 'LogicalScan', planId: 'logical-plan' });
    const physicalA = makeOperator('physical-a', {
      planId: 'physical-plan',
      parentOperatorIds: ['logical'],
    });
    const physicalB = makeOperator('physical-b', {
      planId: 'physical-plan',
      parentOperatorIds: ['logical'],
    });
    physicalA.statistics = {
      custom_statistics: [{ value: { key: 'rows', value: 4 }, quantity: 'rows' }],
    };
    physicalB.statistics = {
      custom_statistics: [{ value: { key: 'rows', value: 6 }, quantity: 'rows' }],
    };
    const logicalPlan = makePlan('logical-plan', {
      edges: [{ source: 'logical-port', target: 'sibling-port' }],
    });
    const bundle = makeBundle(
      { 'logical-plan': logicalPlan, 'physical-plan': makePlan('physical-plan') },
      {
        operators: {
          logical,
          sibling,
          'physical-a': physicalA,
          'physical-b': physicalB,
        },
        ports: {
          'logical-port': makePort('logical-port', 'logical'),
          'sibling-port': makePort('sibling-port', 'sibling'),
        },
      }
    );

    const logicalNode = getPlanDAG(bundle, 'logical-plan').nodes.find(
      node => node.id === 'logical'
    );
    expect(logicalNode?.metadata?.aggregatedStatistics).toEqual([
      { key: 'rows', value: 10, quantity: 'rows' },
    ]);

    logical.statistics = {
      custom_statistics: [{ value: { key: 'rows', value: 2 }, quantity: 'rows' }],
    };
    const logicalNodeWithOwnStats = getPlanDAG(bundle, 'logical-plan').nodes.find(
      node => node.id === 'logical'
    );
    expect(logicalNodeWithOwnStats?.metadata?.aggregatedStatistics).toEqual([]);
    expect(logicalNodeWithOwnStats?.metadata?.operatorStatistics?.statistics).toEqual([
      { key: 'rows', value: 2, quantity: 'rows' },
    ]);
  });

  it('includes transitive related operator IDs', () => {
    const logical = makeOperator('logical', { typeName: 'LogicalJoin', planId: 'logical-plan' });
    const sibling = makeOperator('sibling', { typeName: 'LogicalScan', planId: 'logical-plan' });
    const intermediate = makeOperator('intermediate', {
      typeName: 'DistributedJoin',
      planId: 'distributed-plan',
      parentOperatorIds: ['logical'],
    });
    const physical = makeOperator('physical', {
      typeName: 'HashJoin',
      planId: 'physical-plan',
      parentOperatorIds: ['intermediate'],
    });
    const logicalPort = makePort('logical-port', 'logical');
    const siblingPort = makePort('sibling-port', 'sibling');
    const logicalPlan = makePlan('logical-plan', {
      edges: [{ source: 'logical-port', target: 'sibling-port' }],
    });
    const distributedPlan = makePlan('distributed-plan');
    const physicalPlan = makePlan('physical-plan');
    const bundle = makeBundle(
      {
        'logical-plan': logicalPlan,
        'distributed-plan': distributedPlan,
        'physical-plan': physicalPlan,
      },
      {
        operators: { logical, sibling, intermediate, physical },
        ports: { 'logical-port': logicalPort, 'sibling-port': siblingPort },
      }
    );

    const result = getPlanDAG(bundle, 'logical-plan');
    const relatedOperatorIds = result.nodes.find(n => n.id === 'logical')!.metadata!
      .relatedOperatorIds as string[];

    expect(new Set(relatedOperatorIds)).toEqual(new Set(['intermediate', 'physical']));
    expect(
      new Set(
        (result.nodes.find(n => n.id === 'logical')!.metadata!.relatedOperators as Operator[]).map(
          operator => operator.id
        )
      )
    ).toEqual(new Set(['intermediate', 'physical']));
  });

  it('stops descendant traversal when operator relationships contain a cycle', () => {
    const logical = makeOperator('logical', {
      planId: 'logical-plan',
      parentOperatorIds: ['physical'],
    });
    const sibling = makeOperator('sibling', { planId: 'logical-plan' });
    const physical = makeOperator('physical', {
      planId: 'physical-plan',
      parentOperatorIds: ['logical'],
    });
    const logicalPlan = makePlan('logical-plan', {
      edges: [{ source: 'logical-port', target: 'sibling-port' }],
    });
    const bundle = makeBundle(
      {
        'logical-plan': logicalPlan,
        'physical-plan': makePlan('physical-plan'),
      },
      {
        operators: { logical, sibling, physical },
        ports: {
          'logical-port': makePort('logical-port', 'logical'),
          'sibling-port': makePort('sibling-port', 'sibling'),
        },
      }
    );

    const logicalNode = getPlanDAG(bundle, 'logical-plan').nodes.find(
      node => node.id === 'logical'
    )!;

    expect(logicalNode.metadata!.relatedOperatorIds).toEqual(['physical']);
  });
});

it('hydrates sending and receiving port evidence separately for parallel pipes', () => {
  const source = makeOperator('op1');
  const target = makeOperator('op2');
  const port1 = makePort('port1', 'op1');
  const port2 = makePort('port2', 'op2');
  port1.statistics = {
    custom_statistics: [{ key: 'Volume', value: [{ key: 'bytes', value: 100 }] }],
  };
  port2.statistics = {
    custom_statistics: [{ key: 'Volume', value: [{ key: 'bytes', value: 80 }] }],
  };
  const port3 = makePort('port3', 'op1');
  const port4 = makePort('port4', 'op2');
  const plan = makePlan('p1', {
    edges: [
      { source: 'port1', target: 'port2' },
      { source: 'port3', target: 'port4' },
    ],
  });
  const bundle = makeBundle(
    { p1: plan },
    { operators: { op1: source, op2: target }, ports: { port1, port2, port3, port4 } }
  );
  const { edges } = getPlanDAG(bundle, 'p1');
  expect(edges.map(e => [e.sourcePortId, e.targetPortId])).toEqual([
    ['port1', 'port2'],
    ['port3', 'port4'],
  ]);
  expect(edges[0].portStats).toEqual([
    { key: 'Volume', value: { kind: 'struct', fields: [{ key: 'bytes', value: 100 }] } },
  ]);
  expect(edges[0].statisticFields).toMatchObject([
    {
      value: 100,
      path: [
        ['Volume', 0],
        ['bytes', 0],
      ],
    },
  ]);
  expect(edges[0].targetPortStats).toEqual([
    { key: 'Volume', value: { kind: 'struct', fields: [{ key: 'bytes', value: 80 }] } },
  ]);
});
