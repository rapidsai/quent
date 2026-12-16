// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

export const STAT_CONDITION_MODE = {
  GREATER_THAN: 'gt',
  LESS_THAN: 'lt',
  TOP_N: 'topN',
  ABOVE_MEDIAN: 'aboveMedian',
} as const;

export type StatConditionMode = (typeof STAT_CONDITION_MODE)[keyof typeof STAT_CONDITION_MODE];

export const isStatConditionMode = (value: string): value is StatConditionMode =>
  (Object.values(STAT_CONDITION_MODE) as string[]).includes(value);

/**
 * One statistic condition. `value` means a threshold for gt/lt, a count for
 * topN, and a multiple of the operator type's median for aboveMedian.
 */
export interface StatCondition {
  field: string;
  mode: StatConditionMode;
  value: number;
}

/** A portable selection rule. It holds names and numbers, never operator ids. */
export interface OperatorRule {
  search: string;
  typeNames: readonly string[];
  plans: readonly string[];
  workers: readonly string[];
  statConditions: readonly StatCondition[];
}

/** A physical operator flattened to what the rule needs. */
export interface RuleOperator {
  id: string;
  /** The DAG node this operator is rolled up into. */
  nodeId: string;
  name: string;
  typeName: string;
  plan: string;
  worker?: string;
  stats: Readonly<Record<string, number>>;
  /** The plan the node itself belongs to; Top N ranks nodes within it. */
  nodePlan: string;
  /** The node's own statistics, or the sum over its related operators for a rolled-up node. */
  nodeStats: Readonly<Record<string, number>>;
}

export interface OperatorRuleMatch {
  nodeIds: Set<string>;
}

export const EMPTY_OPERATOR_RULE: OperatorRule = {
  search: '',
  typeNames: [],
  plans: [],
  workers: [],
  statConditions: [],
};

export function isOperatorRuleEmpty(rule: OperatorRule): boolean {
  return (
    rule.search.trim() === '' &&
    rule.typeNames.length === 0 &&
    rule.plans.length === 0 &&
    rule.workers.length === 0 &&
    rule.statConditions.length === 0
  );
}

function median(values: number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 0 ? (sorted[mid - 1] + sorted[mid]) / 2 : sorted[mid];
}

/** Comma separates alternatives; spaces within one alternative must all match. */
function matchesSearch(search: string, operator: RuleOperator): boolean {
  const groups = search
    .toLowerCase()
    .split(',')
    .map(group => group.split(/\s+/).filter(Boolean))
    .filter(terms => terms.length > 0);
  if (groups.length === 0) {
    return true;
  }
  const haystack = `${operator.id} ${operator.name} ${operator.typeName}`.toLowerCase();
  return groups.some(terms => terms.every(term => haystack.includes(term)));
}

function matchesFacets(rule: OperatorRule, operator: RuleOperator): boolean {
  if (rule.typeNames.length > 0) {
    const type = operator.typeName.toLowerCase();
    if (!rule.typeNames.some(name => name.toLowerCase() === type)) {
      return false;
    }
  }
  if (rule.plans.length > 0 && !rule.plans.includes(operator.plan)) {
    return false;
  }
  if (
    rule.workers.length > 0 &&
    (operator.worker === undefined || !rule.workers.includes(operator.worker))
  ) {
    return false;
  }
  return matchesSearch(rule.search, operator);
}

interface ValuedOperator {
  operator: RuleOperator;
  value: number;
}

function withStatValue(operators: readonly RuleOperator[], field: string): ValuedOperator[] {
  return operators.flatMap(operator => {
    const value = operator.stats[field];
    return value === undefined || !Number.isFinite(value) ? [] : [{ operator, value }];
  });
}

/** Per operator type (lowercased), the median of the statistic over the given operators. */
function mediansByType(valued: readonly ValuedOperator[]): Map<string, number> {
  const valuesByType = new Map<string, number[]>();
  for (const { operator, value } of valued) {
    const key = operator.typeName.toLowerCase();
    const values = valuesByType.get(key);
    if (values) {
      values.push(value);
    } else {
      valuesByType.set(key, [value]);
    }
  }
  return new Map([...valuesByType].map(([type, values]) => [type, median(values)] as const));
}

/**
 * Ranks nodes, not operators: each node counts once with its own value (the sum
 * of its operators for a rolled-up node), and the top N are taken within each plan.
 */
function topNodesPerPlan(
  candidates: readonly RuleOperator[],
  field: string,
  limit: number
): Set<string> {
  const count = Math.max(0, Math.floor(limit));
  const nodes = new Map<string, { plan: string; value: number }>();
  for (const { nodeId, nodePlan, nodeStats } of candidates) {
    const value = nodeStats[field];
    if (!nodes.has(nodeId) && value !== undefined && Number.isFinite(value)) {
      nodes.set(nodeId, { plan: nodePlan, value });
    }
  }
  const byPlan = new Map<string, Array<{ nodeId: string; value: number }>>();
  for (const [nodeId, { plan, value }] of nodes) {
    byPlan.set(plan, [...(byPlan.get(plan) ?? []), { nodeId, value }]);
  }
  return new Set(
    [...byPlan.values()].flatMap(entries =>
      [...entries]
        .sort((a, b) => b.value - a.value)
        .slice(0, count)
        .map(entry => entry.nodeId)
    )
  );
}

/** A condition that keeps or drops operators by their own value; Top N ranks nodes instead. */
type FilterCondition = StatCondition & {
  mode: Exclude<StatConditionMode, typeof STAT_CONDITION_MODE.TOP_N>;
};

const isRanking = (condition: StatCondition) => condition.mode === STAT_CONDITION_MODE.TOP_N;
const isFilter = (condition: StatCondition): condition is FilterCondition => !isRanking(condition);

/**
 * The candidate ids that satisfy one filtering condition. The type median is measured
 * across the whole query, so other filters never move what counts as a typical operator.
 */
function operatorsPassingCondition(
  condition: FilterCondition,
  candidates: readonly RuleOperator[],
  allOperators: readonly RuleOperator[]
): Set<string> {
  const withValue = withStatValue(candidates, condition.field);

  switch (condition.mode) {
    case STAT_CONDITION_MODE.GREATER_THAN:
      return new Set(withValue.filter(e => e.value > condition.value).map(e => e.operator.id));
    case STAT_CONDITION_MODE.LESS_THAN:
      return new Set(withValue.filter(e => e.value < condition.value).map(e => e.operator.id));
    case STAT_CONDITION_MODE.ABOVE_MEDIAN: {
      // A physical operator can also sit inside a logical node, so count each one once.
      const uniqueOperators = [...new Map(allOperators.map(e => [e.id, e] as const)).values()];
      const medians = mediansByType(withStatValue(uniqueOperators, condition.field));
      return new Set(
        withValue
          .filter(
            e =>
              e.value >
              (medians.get(e.operator.typeName.toLowerCase()) ?? Infinity) * condition.value
          )
          .map(e => e.operator.id)
      );
    }
  }
}

/**
 * Applies a rule to a query's operators. Fields and conditions are ANDed, and Top N
 * ranks only the operators that passed every other filter.
 * A rolled-up node matches when any of its operators matches.
 */
export function matchOperatorRule(
  rule: OperatorRule,
  operators: readonly RuleOperator[]
): OperatorRuleMatch {
  if (isOperatorRuleEmpty(rule)) {
    return { nodeIds: new Set() };
  }

  const facetMatches = operators.filter(operator => matchesFacets(rule, operator));

  // Filtering conditions run first, so Top N only ranks operators that passed them.
  const candidates = rule.statConditions
    .filter(isFilter)
    .reduce((remaining, condition) => {
      const passing = operatorsPassingCondition(condition, remaining, operators);
      return remaining.filter(operator => passing.has(operator.id));
    }, facetMatches);
  // Top N winners are nodes, so a shared operator in a losing node is not selected.
  // Each plan gets its own top N.
  const winningNodes = rule.statConditions
    .filter(isRanking)
    .map(condition => topNodesPerPlan(candidates, condition.field, condition.value));
  const nodeIds = new Set(
    candidates
      .filter(operator => winningNodes.every(winners => winners.has(operator.nodeId)))
      .map(operator => operator.nodeId)
  );

  return { nodeIds };
}
