// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useEffect, useMemo } from 'react';
import {
  canRuleAddSelection,
  matchOperatorRule,
  planRuleSelectionChanges,
  useOperatorRule,
  useOperatorSelection,
  useOperatorSelectionActions,
  useRuleSelectedNodeIds,
  type RuleOperator,
} from '@quent/hooks';
import type { DAGNode } from '@quent/utils';
import { getOperatorIds, operatorSelectionFromNode } from '../../dag/dagSelection';
import { nodesToRuleOperators } from './ruleOperators';

function sameMembers(a: ReadonlySet<string>, b: ReadonlySet<string>): boolean {
  return a.size === b.size && [...a].every(id => b.has(id));
}

/**
 * Applies the active selection rule to the DAG: matched nodes join the
 * selection next to anything the user clicked. Mount it somewhere that stays
 * alive while the settings popover is closed. `nodes` is every node the rule
 * applies to; `visibleNodes` is the subset the count is reported for.
 */
export function useOperatorRuleSelection(
  nodes: readonly DAGNode[],
  visibleNodes: readonly DAGNode[] = nodes
): {
  operators: RuleOperator[];
  selectedNodeCount: number;
} {
  const [rule] = useOperatorRule();
  const [tracked, setTracked] = useRuleSelectedNodeIds();
  const selection = useOperatorSelection();
  const applySelectionAction = useOperatorSelectionActions();

  const operators = useMemo(() => nodesToRuleOperators(nodes), [nodes]);
  const match = useMemo(() => matchOperatorRule(rule, operators), [rule, operators]);

  const nodesById = useMemo(() => new Map(nodes.map(node => [node.id, node] as const)), [nodes]);

  useEffect(() => {
    const selectedIds = new Set(selection.selections.keys());
    const plan = planRuleSelectionChanges({
      matched: match.nodeIds,
      tracked,
      selected: selectedIds,
    });
    if (plan.add.length === 0 && plan.remove.length === 0 && sameMembers(plan.tracked, tracked)) {
      return;
    }

    for (const selectionId of plan.remove) {
      applySelectionAction({ type: 'remove', selectionId });
    }

    const existing = new Map(
      [...selection.selections].map(([id, { operatorIds }]) => [id, operatorIds] as const)
    );
    const nextTracked = new Set(plan.tracked);
    for (const nodeId of plan.add) {
      const node = nodesById.get(nodeId);
      const resolved = node && operatorSelectionFromNode(node);
      // Skip adds the selection would drop or that would swallow a clicked node.
      if (!resolved || !canRuleAddSelection(resolved.operatorIds, existing, tracked)) {
        nextTracked.delete(nodeId);
        continue;
      }
      applySelectionAction({ type: 'add', ...resolved, detailAttention: 'none' });
      existing.set(nodeId, resolved.operatorIds);
    }
    if (!sameMembers(nextTracked, tracked)) {
      setTracked(nextTracked);
    }
  }, [match, nodesById, selection, tracked, applySelectionAction, setTracked]);

  // The DAG highlights a node when any of its operators is selected, so a node of this plan can
  // be lit by a rule match from another plan. Count the nodes on screen the same way.
  const selectedNodeCount = useMemo(() => {
    const matchedOperatorIds = new Set<string>();
    for (const node of nodes) {
      if (match.nodeIds.has(node.id) && selection.selections.has(node.id)) {
        getOperatorIds(node).forEach(id => matchedOperatorIds.add(id));
      }
    }
    return visibleNodes.filter(node =>
      [...getOperatorIds(node)].some(id => matchedOperatorIds.has(id))
    ).length;
  }, [nodes, visibleNodes, match, selection]);

  return { operators, selectedNodeCount };
}
