// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { RuleOperator } from '@quent/hooks';
import type { DAGNode, DAGStatisticSet, StatisticField } from '@quent/utils';
import type { QueryPlanNodeData } from '../../query-plan/QueryPlanNode';

type NodeMetadata = NonNullable<QueryPlanNodeData['metadata']>;
type RawOperator = NonNullable<NodeMetadata['rawNode']>;

function numericStats(set: DAGStatisticSet | undefined): Record<string, number> {
  const stats: Record<string, number> = {};
  for (const field of set?.fields ?? ([] as StatisticField[])) {
    if (typeof field.value === 'number' || typeof field.value === 'bigint') {
      // Rule thresholds are typed as plain numbers, so values are compared as numbers too.
      stats[field.key] = Number(field.value);
    }
  }
  return stats;
}

/** The node's own numbers, or the sum over its related operators when it has none of its own. */
function nodeStatistics(metadata: NodeMetadata): Record<string, number> {
  const own = numericStats(metadata.operatorStatistics);
  if (Object.keys(own).length > 0 || !metadata.relatedOperatorStatistics?.length) {
    return own;
  }
  const sums: Record<string, number> = {};
  for (const set of metadata.relatedOperatorStatistics) {
    for (const [key, value] of Object.entries(numericStats(set))) {
      sums[key] = (sums[key] ?? 0) + value;
    }
  }
  return sums;
}

function toRuleOperator(
  node: DAGNode,
  metadata: NodeMetadata,
  operator: RawOperator,
  statistics: DAGStatisticSet | undefined
): RuleOperator {
  return {
    id: operator.id,
    nodeId: node.id,
    name: operator.instance_name ?? operator.operator_type_name ?? node.label,
    typeName: operator.operator_type_name ?? node.type,
    plan: metadata.operatorPlanLabels?.[operator.id] ?? operator.plan_id ?? '',
    worker: metadata.operatorWorkerLabels?.[operator.id],
    stats: numericStats(statistics),
    nodePlan:
      metadata.operatorPlanLabels?.[node.id] ?? metadata.rawNode?.plan_id ?? operator.plan_id ?? '',
    nodeStats: nodeStatistics(metadata),
  };
}

/**
 * Flattens DAG nodes into the per-operator records the selection rule matches on.
 * A rolled-up node yields its root operator plus one record per related (descendant) operator.
 */
export function nodesToRuleOperators(nodes: readonly DAGNode[]): RuleOperator[] {
  return nodes.flatMap(node => {
    const metadata = node.metadata as NodeMetadata | undefined;
    if (!metadata) {
      return [];
    }
    const root = metadata.rawNode
      ? [toRuleOperator(node, metadata, metadata.rawNode, metadata.operatorStatistics)]
      : [];
    const descendants = (metadata.relatedOperators ?? []).map((operator, index) =>
      toRuleOperator(node, metadata, operator, metadata.relatedOperatorStatistics?.[index])
    );
    return [...root, ...descendants];
  });
}
