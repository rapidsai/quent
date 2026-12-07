// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { isNumericValue, unwrapTaggedValue } from '@quent/utils';
import type { EntityRef, QueryBundle } from '@quent/utils';

type NumericValue = number | bigint;
export type SerializedQueryDiffValue = number | string;

export type QueryDiffScope = 'logical' | 'physical';

export interface QueryDiffRow {
  scope: QueryDiffScope;
  operatorType: string;
  metric: string;
  quantity: string | null;
  baseline: SerializedQueryDiffValue | null;
  candidate: SerializedQueryDiffValue | null;
  delta: SerializedQueryDiffValue | null;
  deltaPercent: number | null;
}

export type QueryDiffSummary = Omit<QueryDiffRow, 'operatorType'>;

export interface QueryDiffResult {
  baseline: {
    source?: string;
    engineId: string | null;
    queryId: string;
    durationSeconds: number;
  };
  comparisons: QueryDiffComparison[];
  metrics: string[];
  limitations: string[];
}

export interface QueryDiffComparison {
  candidate: {
    source?: string;
    engineId: string | null;
    queryId: string;
    durationSeconds: number;
  };
  summary: QueryDiffSummary[];
  rows: QueryDiffRow[];
}

export interface QueryDiffBundle {
  source?: string;
  engineId?: string | null;
  bundle: QueryBundle<EntityRef>;
}

export interface QueryDiffOptions {
  metrics?: readonly string[];
}

interface AggregatedMetric {
  scope: QueryDiffScope;
  operatorType: string;
  metric: string;
  quantity: string | null;
  value: NumericValue;
}

interface OperatorGroup {
  scope: QueryDiffScope;
  operatorType: string;
}

export const ACTIVE_SPAN_METRIC = 'active_span_s';

type NormalizedNumericPair =
  | { kind: 'number'; left: number; right: number }
  | { kind: 'bigint'; left: bigint; right: bigint }
  | { kind: 'incompatible' };

function normalizeNumericPair(left: NumericValue, right: NumericValue): NormalizedNumericPair {
  if (typeof left === 'bigint' && typeof right === 'bigint') {
    return { kind: 'bigint', left, right };
  }
  if (typeof left === 'number' && typeof right === 'number') {
    return { kind: 'number', left, right };
  }
  const numberValue = typeof left === 'number' ? left : (right as number);
  if (!Number.isSafeInteger(numberValue)) {
    return { kind: 'incompatible' };
  }
  return typeof left === 'bigint'
    ? { kind: 'bigint', left, right: BigInt(numberValue) }
    : { kind: 'bigint', left: BigInt(numberValue), right: right as bigint };
}

function addNumeric(left: NumericValue, right: NumericValue): NumericValue | null {
  const values = normalizeNumericPair(left, right);
  if (values.kind === 'incompatible') {
    return null;
  }
  if (values.kind === 'bigint') {
    return values.left + values.right;
  }
  const sum = values.left + values.right;
  if (
    Number.isSafeInteger(values.left) &&
    Number.isSafeInteger(values.right) &&
    !Number.isSafeInteger(sum)
  ) {
    return BigInt(values.left) + BigInt(values.right);
  }
  return sum;
}

function subtractNumeric(left: NumericValue, right: NumericValue): NumericValue | null {
  const values = normalizeNumericPair(left, right);
  if (values.kind === 'incompatible') {
    return null;
  }
  if (values.kind === 'bigint') {
    return values.left - values.right;
  }
  const difference = values.left - values.right;
  if (
    Number.isSafeInteger(values.left) &&
    Number.isSafeInteger(values.right) &&
    !Number.isSafeInteger(difference)
  ) {
    return BigInt(values.left) - BigInt(values.right);
  }
  return difference;
}

function serializeNumeric(value: NumericValue): SerializedQueryDiffValue {
  return typeof value === 'bigint' ? value.toString() : value;
}

function metricKey(
  scope: QueryDiffScope,
  operatorType: string,
  metric: string,
  quantity: string | null
): string {
  return [scope, operatorType, metric, quantity ?? ''].join('\0');
}

function aggregateBundle(
  bundle: QueryBundle<EntityRef>,
  selectedMetrics?: ReadonlySet<string>,
  skippedMetrics?: Set<string>
): Map<string, AggregatedMetric> {
  const aggregated = new Map<string, AggregatedMetric>();
  const add = (
    scope: QueryDiffScope,
    operatorType: string,
    metric: string,
    quantity: string | null,
    value: NumericValue
  ) => {
    if ((selectedMetrics && !selectedMetrics.has(metric)) || skippedMetrics?.has(metric)) {
      return;
    }
    const key = metricKey(scope, operatorType, metric, quantity);
    const current = aggregated.get(key);
    const nextValue = current ? addNumeric(current.value, value) : value;
    if (nextValue === null) {
      skippedMetrics?.add(metric);
      return;
    }
    aggregated.set(key, {
      scope,
      operatorType,
      metric,
      quantity,
      value: nextValue,
    });
  };

  const operators = Object.values(bundle.entities.operators)
    .filter(operator => operator !== null && operator !== undefined)
    .sort((left, right) => left.id.localeCompare(right.id));
  const rolledUpLogicalOperatorIds = new Set(
    operators.flatMap(operator =>
      operator.parent_operator_ids.filter(parentId => {
        const childPlan = operator.plan_id ? bundle.entities.plans[operator.plan_id] : undefined;
        const parent = bundle.entities.operators[parentId];
        const parentPlan = parent?.plan_id ? bundle.entities.plans[parent.plan_id] : undefined;
        return (
          childPlan !== undefined && childPlan.worker_id !== null && parentPlan?.worker_id === null
        );
      })
    )
  );

  for (const operator of operators) {
    const plan = operator.plan_id ? bundle.entities.plans[operator.plan_id] : undefined;
    if (!plan) {
      throw new Error(`Operator "${operator.id}" does not reference an available plan.`);
    }
    const operatorType = operator.operator_type_name ?? '(unknown)';
    if (plan.worker_id === null && rolledUpLogicalOperatorIds.has(operator.id)) {
      continue;
    }
    const groups: OperatorGroup[] =
      plan.worker_id === null
        ? [{ scope: 'logical', operatorType }]
        : [{ scope: 'physical', operatorType }];
    if (plan.worker_id !== null) {
      const logicalParentTypes = [
        ...new Set(
          operator.parent_operator_ids.flatMap(parentId => {
            const parent = bundle.entities.operators[parentId];
            const parentPlan = parent?.plan_id ? bundle.entities.plans[parent.plan_id] : undefined;
            return parent && parentPlan?.worker_id === null
              ? [parent.operator_type_name ?? '(unknown)']
              : [];
          })
        ),
      ].sort();
      if (logicalParentTypes.length > 0) {
        groups.push({
          scope: 'logical',
          operatorType: logicalParentTypes.join(', '),
        });
      }
    }
    const addForGroups = (metric: string, quantity: string | null, value: NumericValue) => {
      for (const group of groups) {
        add(group.scope, group.operatorType, metric, quantity, value);
      }
    };

    if (operator.active_span) {
      const duration = operator.active_span.end - operator.active_span.start;
      if (!Number.isFinite(duration) || duration < 0) {
        throw new Error(`Operator "${operator.id}" has an invalid active span.`);
      }
      addForGroups(ACTIVE_SPAN_METRIC, 'seconds', duration);
    }

    for (const statistic of operator.statistics?.custom_statistics ?? []) {
      if (statistic.value.value === null || statistic.value.value === undefined) {
        continue;
      }
      const value = unwrapTaggedValue(statistic.value.value);
      if (isNumericValue(value)) {
        addForGroups(statistic.value.key, statistic.quantity, value);
      }
    }
  }

  return aggregated;
}

function bundleMetricNames(bundle: QueryBundle<EntityRef>): Set<string> {
  const metrics = new Set<string>();
  const operators = Object.values(bundle.entities.operators).filter(
    operator => operator !== null && operator !== undefined
  );
  const rolledUpLogicalOperatorIds = new Set(
    operators.flatMap(operator =>
      operator.parent_operator_ids.filter(parentId => {
        const childPlan = operator.plan_id ? bundle.entities.plans[operator.plan_id] : undefined;
        const parent = bundle.entities.operators[parentId];
        const parentPlan = parent?.plan_id ? bundle.entities.plans[parent.plan_id] : undefined;
        return (
          childPlan !== undefined && childPlan.worker_id !== null && parentPlan?.worker_id === null
        );
      })
    )
  );

  for (const operator of operators) {
    const plan = operator.plan_id ? bundle.entities.plans[operator.plan_id] : undefined;
    if (!plan) {
      throw new Error(`Operator "${operator.id}" does not reference an available plan.`);
    }
    if (plan.worker_id === null && rolledUpLogicalOperatorIds.has(operator.id)) {
      continue;
    }
    if (operator.active_span) {
      metrics.add(ACTIVE_SPAN_METRIC);
    }
    for (const statistic of operator.statistics?.custom_statistics ?? []) {
      if (statistic.value.value === null || statistic.value.value === undefined) {
        continue;
      }
      if (isNumericValue(unwrapTaggedValue(statistic.value.value))) {
        metrics.add(statistic.value.key);
      }
    }
  }
  return metrics;
}

export function commonQueryMetrics(bundles: readonly QueryBundle<EntityRef>[]): string[] {
  if (bundles.length === 0) {
    return [];
  }
  const metricSets = bundles.map(bundleMetricNames);
  return [...metricSets[0]!]
    .filter(metric => metricSets.every(available => available.has(metric)))
    .sort((left, right) => {
      if (left === ACTIVE_SPAN_METRIC) {
        return -1;
      }
      if (right === ACTIVE_SPAN_METRIC) {
        return 1;
      }
      return left.localeCompare(right);
    });
}

function deltaPercent(
  baseline: NumericValue,
  candidate: NumericValue,
  delta: NumericValue
): number | null {
  const values = normalizeNumericPair(baseline, candidate);
  if (values.kind === 'incompatible') {
    return null;
  }
  if (values.kind === 'bigint') {
    if (values.left === 0n) {
      return values.right === 0n ? 0 : null;
    }
    const deltaNumber = Number(delta);
    const denominator = Number(values.left < 0n ? -values.left : values.left);
    return Number.isFinite(deltaNumber) && Number.isFinite(denominator)
      ? (deltaNumber / denominator) * 100
      : null;
  }
  const baselineNumber = values.left;
  const candidateNumber = values.right;
  const deltaNumber = Number(delta);
  if (
    !Number.isFinite(baselineNumber) ||
    !Number.isFinite(candidateNumber) ||
    !Number.isFinite(deltaNumber)
  ) {
    return null;
  }
  if (baselineNumber === 0) {
    return candidateNumber === 0 ? 0 : null;
  }
  return (deltaNumber / Math.abs(baselineNumber)) * 100;
}

function compareAggregates(
  baseline: Map<string, AggregatedMetric>,
  candidate: Map<string, AggregatedMetric>,
  metrics?: ReadonlySet<string>,
  skippedMetrics?: Set<string>
): QueryDiffRow[] {
  const keys = new Set([...baseline.keys(), ...candidate.keys()]);
  const rows: QueryDiffRow[] = [];
  for (const key of keys) {
    const baselineMetric = baseline.get(key);
    const candidateMetric = candidate.get(key);
    const descriptor = baselineMetric ?? candidateMetric!;
    if ((metrics && !metrics.has(descriptor.metric)) || skippedMetrics?.has(descriptor.metric)) {
      continue;
    }
    const baselineValue = baselineMetric?.value ?? null;
    const candidateValue = candidateMetric?.value ?? null;
    let delta: NumericValue | null = null;
    if (baselineValue !== null && candidateValue !== null) {
      delta = subtractNumeric(candidateValue, baselineValue);
      if (delta === null) {
        skippedMetrics?.add(descriptor.metric);
        continue;
      }
    }

    rows.push({
      scope: descriptor.scope,
      operatorType: descriptor.operatorType,
      metric: descriptor.metric,
      quantity: descriptor.quantity,
      baseline: baselineValue === null ? null : serializeNumeric(baselineValue),
      candidate: candidateValue === null ? null : serializeNumeric(candidateValue),
      delta: delta === null ? null : serializeNumeric(delta),
      deltaPercent:
        baselineValue === null || candidateValue === null || delta === null
          ? null
          : deltaPercent(baselineValue, candidateValue, delta),
    });
  }
  return rows
    .filter(row => !skippedMetrics?.has(row.metric))
    .sort(
      (left, right) =>
        left.scope.localeCompare(right.scope) ||
        left.operatorType.localeCompare(right.operatorType) ||
        (left.metric === ACTIVE_SPAN_METRIC ? -1 : right.metric === ACTIVE_SPAN_METRIC ? 1 : 0) ||
        left.metric.localeCompare(right.metric) ||
        (left.quantity ?? '').localeCompare(right.quantity ?? '')
    );
}

function summarizeAggregates(
  aggregates: ReadonlyMap<string, AggregatedMetric>,
  metrics?: ReadonlySet<string>,
  skippedMetrics?: Set<string>
): Map<string, AggregatedMetric> {
  const summaries = new Map<string, AggregatedMetric>();
  for (const aggregate of aggregates.values()) {
    if ((metrics && !metrics.has(aggregate.metric)) || skippedMetrics?.has(aggregate.metric)) {
      continue;
    }
    const key = metricKey(aggregate.scope, 'All operators', aggregate.metric, aggregate.quantity);
    const current = summaries.get(key);
    const nextValue = current ? addNumeric(current.value, aggregate.value) : aggregate.value;
    if (nextValue === null) {
      skippedMetrics?.add(aggregate.metric);
      continue;
    }
    summaries.set(key, {
      ...aggregate,
      operatorType: 'All operators',
      value: nextValue,
    });
  }
  return summaries;
}

function compareSummaries(
  baseline: ReadonlyMap<string, AggregatedMetric>,
  candidate: ReadonlyMap<string, AggregatedMetric>,
  metrics?: ReadonlySet<string>,
  skippedMetrics?: Set<string>
): QueryDiffSummary[] {
  return compareAggregates(
    summarizeAggregates(baseline, metrics, skippedMetrics),
    summarizeAggregates(candidate, metrics, skippedMetrics),
    metrics,
    skippedMetrics
  ).map(row => ({
    scope: row.scope,
    metric: row.metric,
    quantity: row.quantity,
    baseline: row.baseline,
    candidate: row.candidate,
    delta: row.delta,
    deltaPercent: row.deltaPercent,
  }));
}

export function diffQueryBundles(
  baseline: QueryDiffBundle,
  candidates: readonly QueryDiffBundle[],
  options: QueryDiffOptions = {}
): QueryDiffResult {
  if (candidates.length === 0) {
    throw new Error('At least one candidate query bundle is required.');
  }
  const selectedMetrics = options.metrics ? new Set(options.metrics) : undefined;
  const skippedMetrics = new Set<string>();
  const baselineMetrics = aggregateBundle(baseline.bundle, selectedMetrics, skippedMetrics);
  const rawComparisons = candidates.map(candidate => {
    const candidateMetrics = aggregateBundle(candidate.bundle, selectedMetrics, skippedMetrics);
    return {
      candidate: {
        ...(candidate.source ? { source: candidate.source } : {}),
        engineId: candidate.engineId ?? null,
        queryId: candidate.bundle.query_id,
        durationSeconds: candidate.bundle.duration_s,
      },
      summary: compareSummaries(baselineMetrics, candidateMetrics, selectedMetrics, skippedMetrics),
      rows: compareAggregates(baselineMetrics, candidateMetrics, selectedMetrics, skippedMetrics),
    };
  });
  const comparisons =
    skippedMetrics.size === 0
      ? rawComparisons
      : rawComparisons.map(comparison => ({
          ...comparison,
          summary: comparison.summary.filter(row => !skippedMetrics.has(row.metric)),
          rows: comparison.rows.filter(row => !skippedMetrics.has(row.metric)),
        }));

  return {
    baseline: {
      ...(baseline.source ? { source: baseline.source } : {}),
      engineId: baseline.engineId ?? null,
      queryId: baseline.bundle.query_id,
      durationSeconds: baseline.bundle.duration_s,
    },
    comparisons,
    metrics: (
      options.metrics?.slice() ?? [
        ...new Set(comparisons.flatMap(comparison => comparison.rows.map(row => row.metric))),
      ]
    )
      .filter(metric => !skippedMetrics.has(metric))
      .sort(),
    limitations: [
      'Operator metrics are summed by type; the result does not align individual operator instances.',
      'active_span_s includes idle gaps and is not CPU or GPU execution time.',
      'A missing metric is shown as unavailable and does not receive a numeric delta.',
      'Logical rows roll physical metrics up through parent_operator_ids; standalone logical operators use direct metrics.',
      'Physical operators with multiple logical parent types use one composite logical type.',
      'Summary totals are separate logical and physical views and must not be added together.',
      ...[...skippedMetrics]
        .sort()
        .map(
          metric =>
            `Skipped metric "${metric}" because it combines bigint values with fractional or unsafe numbers.`
        ),
    ],
  };
}
