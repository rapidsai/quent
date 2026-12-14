// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { DynamicAttribute, Query } from '@quent/utils';

export type RegressionIterationClass = 'warmup' | 'hot';
export type RegressionRankClass = RegressionIterationClass | 'all';

export type RegressionAlignment =
  | {
      mode: 'sequence';
      executionsPerQuery: number;
      warmupCount: number;
    }
  | {
      mode: 'attribute';
      keys: string[];
      warmupCount: number;
    };

export interface RegressionExecution {
  iteration: number;
  iterationClass: RegressionIterationClass;
  baseline: Query;
  candidate: Query;
  baselineSeconds: number;
  candidateSeconds: number;
  deltaSeconds: number;
  deltaPercent: number | null;
}

export interface RegressionRankGroup {
  ordinal: number;
  alignmentKey: string;
  executions: RegressionExecution[];
  baselineSeconds: number;
  candidateSeconds: number;
  deltaSeconds: number;
  deltaPercent: number | null;
  shareOfPositiveRegression: number | null;
}

export interface RegressionRankSummary {
  baselineSeconds: number;
  candidateSeconds: number;
  deltaSeconds: number;
  deltaPercent: number | null;
}

export interface RegressionRankResult {
  alignment: RegressionAlignment;
  rankClass: RegressionRankClass;
  groups: RegressionRankGroup[];
  warmup: RegressionRankSummary;
  hot: RegressionRankSummary;
  all: RegressionRankSummary;
  unmatchedBaseline: Query[];
  unmatchedCandidate: Query[];
  ambiguousBaseline: Query[];
  ambiguousCandidate: Query[];
  limitations: string[];
}

function queryTime(query: Query): bigint {
  return query.start_unix_ns ?? 0n;
}

function ordered(queries: readonly Query[]): Query[] {
  return [...queries].sort(
    (left, right) =>
      (queryTime(left) < queryTime(right) ? -1 : queryTime(left) > queryTime(right) ? 1 : 0) ||
      left.id.localeCompare(right.id)
  );
}

function canonical(value: unknown): string {
  if (typeof value === 'bigint') {
    return value.toString();
  }
  if (Array.isArray(value)) {
    return `[${value.map(canonical).join(',')}]`;
  }
  if (value && typeof value === 'object') {
    return `{${Object.entries(value)
      .sort(([left], [right]) => left.localeCompare(right))
      .map(([key, entry]) => `${key}:${canonical(entry)}`)
      .join(',')}}`;
  }
  return JSON.stringify(value);
}

function attributeMap(attributes: readonly DynamicAttribute[]): Map<string, string> {
  return new Map(attributes.map(attribute => [attribute.key, canonical(attribute.value)]));
}

function alignmentKey(query: Query, keys: readonly string[]): string | null {
  const attributes = attributeMap(query.custom_attributes);
  const values = keys.map(key => attributes.get(key));
  return values.some(value => value === undefined)
    ? null
    : keys.map((key, index) => `${key}=${values[index]}`).join('|');
}

function chunks<T>(values: readonly T[], size: number): T[][] {
  const result: T[][] = [];
  for (let index = 0; index + size <= values.length; index += size) {
    result.push(values.slice(index, index + size));
  }
  return result;
}

function percent(baseline: number, delta: number): number | null {
  return baseline === 0 ? null : (delta / baseline) * 100;
}

function summary(executions: readonly RegressionExecution[]): RegressionRankSummary {
  const baselineSeconds = executions.reduce((total, item) => total + item.baselineSeconds, 0);
  const candidateSeconds = executions.reduce((total, item) => total + item.candidateSeconds, 0);
  const deltaSeconds = candidateSeconds - baselineSeconds;
  return {
    baselineSeconds,
    candidateSeconds,
    deltaSeconds,
    deltaPercent: percent(baselineSeconds, deltaSeconds),
  };
}

function completedSeconds(query: Query): number | null {
  const value = query.completed_s;
  return value !== null && Number.isFinite(value) && value >= 0 ? value : null;
}

function groupedByAttributes(
  queries: readonly Query[],
  keys: readonly string[]
): { groups: Map<string, Query[]>; unmatched: Query[] } {
  const groups = new Map<string, Query[]>();
  const unmatched: Query[] = [];
  for (const query of ordered(queries)) {
    const key = alignmentKey(query, keys);
    if (key === null) {
      unmatched.push(query);
      continue;
    }
    const group = groups.get(key) ?? [];
    group.push(query);
    groups.set(key, group);
  }
  return { groups, unmatched };
}

function orderedWithoutAmbiguity(
  queries: readonly Query[],
  requireRecordedStart: boolean
): { ordered: Query[]; ambiguous: Query[] } {
  if (!requireRecordedStart && queries.length <= 1) {
    return { ordered: [...queries], ambiguous: [] };
  }
  const byStart = new Map<bigint, Query[]>();
  const ambiguous: Query[] = [];
  for (const query of queries) {
    if (query.start_unix_ns === null) {
      ambiguous.push(query);
      continue;
    }
    const group = byStart.get(query.start_unix_ns) ?? [];
    group.push(query);
    byStart.set(query.start_unix_ns, group);
  }
  const unambiguous: Query[] = [];
  for (const group of byStart.values()) {
    if (group.length === 1) {
      unambiguous.push(group[0]!);
    } else {
      ambiguous.push(...group);
    }
  }
  return { ordered: ordered(unambiguous), ambiguous: ordered(ambiguous) };
}

export function rankQueryRegressions(
  baselineQueries: readonly Query[],
  candidateQueries: readonly Query[],
  alignment: RegressionAlignment,
  rankClass: RegressionRankClass = 'all'
): RegressionRankResult {
  if (alignment.warmupCount < 0 || !Number.isInteger(alignment.warmupCount)) {
    throw new Error('warmupCount must be a non-negative integer.');
  }

  let baselineGroups: Array<[string, Query[]]>;
  let candidateGroups: Map<string, Query[]>;
  let unmatchedBaseline: Query[] = [];
  let unmatchedCandidate: Query[] = [];
  let ambiguousBaseline: Query[] = [];
  let ambiguousCandidate: Query[] = [];
  const limitations: string[] = [
    'Durations use the query catalog completed_s offset, not external benchmark wall time.',
  ];

  if (alignment.mode === 'sequence') {
    if (
      alignment.executionsPerQuery <= 0 ||
      !Number.isInteger(alignment.executionsPerQuery) ||
      alignment.warmupCount >= alignment.executionsPerQuery
    ) {
      throw new Error('executionsPerQuery must be a positive integer greater than warmupCount.');
    }
    const baseline = orderedWithoutAmbiguity(baselineQueries, true);
    const candidate = orderedWithoutAmbiguity(candidateQueries, true);
    ambiguousBaseline = baseline.ambiguous;
    ambiguousCandidate = candidate.ambiguous;
    if (baseline.ambiguous.length > 0) {
      baselineGroups = [];
      unmatchedBaseline = baseline.ordered;
    } else {
      baselineGroups = chunks(baseline.ordered, alignment.executionsPerQuery).map(
        (group, index) => [`sequence:${index + 1}`, group]
      );
      unmatchedBaseline = baseline.ordered.slice(
        baselineGroups.length * alignment.executionsPerQuery
      );
    }
    if (candidate.ambiguous.length > 0) {
      candidateGroups = new Map();
      unmatchedCandidate = candidate.ordered;
    } else {
      candidateGroups = new Map(
        chunks(candidate.ordered, alignment.executionsPerQuery).map((group, index) => [
          `sequence:${index + 1}`,
          group,
        ])
      );
      unmatchedCandidate = candidate.ordered.slice(
        candidateGroups.size * alignment.executionsPerQuery
      );
    }
    limitations.push(
      'Sequence alignment relies on recorded start order and the explicitly supplied executions-per-query.'
    );
  } else {
    if (alignment.keys.length === 0) {
      throw new Error('Attribute alignment requires at least one key.');
    }
    const baseline = groupedByAttributes(baselineQueries, alignment.keys);
    const candidate = groupedByAttributes(candidateQueries, alignment.keys);
    unmatchedBaseline = baseline.unmatched;
    unmatchedCandidate = candidate.unmatched;
    baselineGroups = [];
    for (const [key, group] of [...baseline.groups.entries()].sort(([left], [right]) =>
      left.localeCompare(right)
    )) {
      const resolved = orderedWithoutAmbiguity(group, false);
      if (resolved.ambiguous.length > 0) {
        ambiguousBaseline.push(...resolved.ambiguous);
        unmatchedBaseline.push(...resolved.ordered);
      } else {
        baselineGroups.push([key, resolved.ordered]);
      }
    }
    candidateGroups = new Map();
    for (const [key, group] of candidate.groups) {
      const resolved = orderedWithoutAmbiguity(group, false);
      if (resolved.ambiguous.length > 0) {
        ambiguousCandidate.push(...resolved.ambiguous);
        unmatchedCandidate.push(...resolved.ordered);
      } else {
        candidateGroups.set(key, resolved.ordered);
      }
    }
  }
  if (ambiguousBaseline.length > 0 || ambiguousCandidate.length > 0) {
    limitations.push(
      'Records without a unique recorded start order are reported as ambiguous and excluded from alignment.'
    );
  }

  const groups: RegressionRankGroup[] = [];
  baselineGroups.forEach(([key, baselineGroup], index) => {
    const candidateGroup = candidateGroups.get(key);
    if (!candidateGroup) {
      unmatchedBaseline.push(...baselineGroup);
      return;
    }
    candidateGroups.delete(key);
    const pairCount = Math.min(baselineGroup.length, candidateGroup.length);
    const executions: RegressionExecution[] = [];
    for (let iteration = 0; iteration < pairCount; iteration += 1) {
      const baseline = baselineGroup[iteration]!;
      const candidate = candidateGroup[iteration]!;
      const baselineSeconds = completedSeconds(baseline);
      const candidateSeconds = completedSeconds(candidate);
      if (baselineSeconds === null || candidateSeconds === null) {
        unmatchedBaseline.push(baseline);
        unmatchedCandidate.push(candidate);
        continue;
      }
      const deltaSeconds = candidateSeconds - baselineSeconds;
      executions.push({
        iteration,
        iterationClass: iteration < alignment.warmupCount ? 'warmup' : 'hot',
        baseline,
        candidate,
        baselineSeconds,
        candidateSeconds,
        deltaSeconds,
        deltaPercent: percent(baselineSeconds, deltaSeconds),
      });
    }
    unmatchedBaseline.push(...baselineGroup.slice(pairCount));
    unmatchedCandidate.push(...candidateGroup.slice(pairCount));
    const rankedExecutions =
      rankClass === 'all'
        ? executions
        : executions.filter(item => item.iterationClass === rankClass);
    const totals = summary(rankedExecutions);
    groups.push({
      ordinal: index + 1,
      alignmentKey: key,
      executions,
      ...totals,
      shareOfPositiveRegression: null,
    });
  });
  for (const group of candidateGroups.values()) {
    unmatchedCandidate.push(...group);
  }

  const positiveRegression = groups.reduce(
    (total, group) => total + Math.max(0, group.deltaSeconds),
    0
  );
  for (const group of groups) {
    group.shareOfPositiveRegression =
      positiveRegression === 0 ? null : Math.max(0, group.deltaSeconds) / positiveRegression;
  }
  groups.sort(
    (left, right) =>
      right.deltaSeconds - left.deltaSeconds || left.alignmentKey.localeCompare(right.alignmentKey)
  );

  const executions = groups.flatMap(group => group.executions);
  return {
    alignment,
    rankClass,
    groups,
    warmup: summary(executions.filter(item => item.iterationClass === 'warmup')),
    hot: summary(executions.filter(item => item.iterationClass === 'hot')),
    all: summary(executions),
    unmatchedBaseline,
    unmatchedCandidate,
    ambiguousBaseline,
    ambiguousCandidate,
    limitations,
  };
}
