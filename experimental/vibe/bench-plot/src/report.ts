// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

export type BenchLanguage = 'rust' | 'cpp' | 'python';
export type BenchImplementation = string | { quent: ['tokio' | 'per-thread', 'std' | 'quanta'] };

export interface BenchCase {
  implementation: BenchImplementation;
  language?: BenchLanguage;
  exporter: string | null;
  event_shape: string | null;
  threads: number;
  latency?: {
    num_batches: number;
    batch_size: number;
    num_warmup_batches: number;
    batch_pause_interval_us: number;
    preflight_call: boolean;
    total_call_count: number;
    discarded_call_count: number | null;
    thread_batch_elapsed_ns: number[][];
    average_ns_per_iteration: number;
  };
  throughput?: { events: number; bursts: Array<{ bytes: number; elapsed_ns: number }> };
}

export interface BenchReport {
  system: {
    captured_at_unix_seconds: number;
    os: string;
    architecture: string;
    export_storage?: 'ram-backed' | 'unspecified' | null;
    cpu_model: string | null;
    available_cpu_count: number | null;
    build_profile: string | null;
    git_commit: string | null;
    git_dirty: boolean | null;
    rustc_version: string | null;
  };
  cases: BenchCase[];
}

export interface BoxSummary {
  low: number;
  q1: number;
  median: number;
  q3: number;
  high: number;
  outliers: number[];
}

const languageLabels: Record<BenchLanguage, string> = { rust: 'Rust', cpp: 'C++', python: 'Python' };

export function caseLanguage(value: BenchCase): BenchLanguage {
  return value.language ?? 'rust';
}

export function languageLabel(language: BenchLanguage): string {
  return languageLabels[language];
}

export function availableLanguages(report: BenchReport): BenchLanguage[] {
  const found = new Set(report.cases.map(caseLanguage));
  return (['rust', 'cpp', 'python'] as BenchLanguage[]).filter((language) => found.has(language));
}

export function implementationName(value: BenchImplementation): string {
  if (typeof value === 'string') return value;
  const [channel, clock] = value.quent;
  return ['quent', channel === 'per-thread' ? 'pt' : '', clock === 'quanta' ? 'quanta' : '']
    .filter(Boolean).join('-');
}

export function caseLabel(value: BenchCase): string {
  if (value.event_shape === null) return `${languageLabel(caseLanguage(value))} / empty loop`;
  const name = implementationName(value.implementation);
  const framework = name === 'quent' ? 'Quent' : name;
  return `${framework} / ${value.exporter ?? 'default'}`;
}

export function discardedCallCount(value: BenchCase): number | null {
  return value.latency?.discarded_call_count ?? null;
}

export function hasDiscardedCalls(value: BenchCase): boolean {
  return (discardedCallCount(value) ?? 0) > 0;
}

export function caseAxisLabel(value: BenchCase): string {
  return `${hasDiscardedCalls(value) ? '⚠ ' : ''}${caseLabel(value)}`;
}

export function isNoopCase(value: BenchCase): boolean {
  const latency = value.latency;
  return latency !== undefined && latency.total_call_count > 0 && latency.discarded_call_count === latency.total_call_count;
}

export type ThroughputUnit = 'events/s' | 'B/s';

export function burstRates(item: BenchCase, unit: ThroughputUnit): number[] {
  const { events, bursts } = item.throughput!;
  return bursts.map((burst) => (unit === 'events/s' ? events : burst.bytes) * 1e9 / burst.elapsed_ns);
}

export function throughputRate(item: BenchCase, unit: ThroughputUnit): number {
  const rates = burstRates(item, unit);
  return rates.reduce((sum, rate) => sum + rate, 0) / rates.length;
}

export function byteRateScale(maxRate: number) {
  const prefixes = ['', 'k', 'M', 'G', 'T', 'P', 'E', 'Z', 'Y'];
  let index = 0;
  while (index + 1 < prefixes.length && maxRate >= 1000 ** (index + 1)) index++;
  return { divisor: 1000 ** index, unit: `${prefixes[index]}B/s` };
}

export function sortCasesByAverage(cases: BenchCase[]): BenchCase[] {
  return [...cases].sort((a, b) => a.latency!.average_ns_per_iteration - b.latency!.average_ns_per_iteration ||
    caseLabel(a).localeCompare(caseLabel(b)));
}

const indigo = { color: '#332288', fill: '#88CCEE' };
const rose = { color: '#CC6677', fill: '#DDCC77' };
const green = { color: '#117733', fill: '#44AA99' };
const gray = { color: '#525966', fill: '#D5D9DF' };

const categories = {
  tokio: { label: 'Tokio (quent)', ...green },
  'per-thread': { label: 'Per-thread (quent-pt)', ...rose },
  postcard: { label: 'Postcard', ...green },
  msgpack: { label: 'MessagePack', ...rose },
  ndjson: { label: 'NDJSON', ...indigo },
  empty: { label: 'Empty loop', ...gray },
  other: { label: 'Other', ...gray },
};

export function plotCategory(item: BenchCase) {
  if (item.event_shape === null) return categories.empty;
  if (item.throughput) {
    const exporter = item.exporter;
    return exporter === 'postcard' || exporter === 'msgpack' || exporter === 'ndjson'
      ? categories[exporter] : categories.other;
  }
  return typeof item.implementation === 'string' ? categories.other : categories[item.implementation.quent[0]];
}

export function plotLegend(cases: BenchCase[]) {
  const visible = new Set(cases.map(plotCategory));
  return Object.values(categories).filter((category) => category !== categories.empty && visible.has(category));
}

export function batchAverages(value: BenchCase): number[] {
  const latency = value.latency!;
  return Array.from({ length: latency.num_batches }, (_, batch) =>
    latency.thread_batch_elapsed_ns.reduce((sum, thread) => sum + thread[batch], 0) /
    value.threads / latency.batch_size);
}

export function nearestRank(sorted: number[], percentage: number): number {
  return sorted[Math.max(0, Math.ceil(sorted.length * percentage / 100) - 1)];
}

export function boxSummary(samples: number[]): BoxSummary {
  const sorted = [...samples].sort((a, b) => a - b);
  const q1 = nearestRank(sorted, 25);
  const median = nearestRank(sorted, 50);
  const q3 = nearestRank(sorted, 75);
  const fenceLow = q1 - 1.5 * (q3 - q1);
  const fenceHigh = q3 + 1.5 * (q3 - q1);
  return {
    low: sorted.find((sample) => sample >= fenceLow)!,
    q1,
    median,
    q3,
    high: sorted.findLast((sample) => sample <= fenceHigh)!,
    outliers: sorted.filter((sample) => sample < fenceLow || sample > fenceHigh),
  };
}

export function payloadGroups(report: BenchReport, language: BenchLanguage = 'rust', includeNoop = true,
  includeDiscarded = true): Array<{ name: string; threads: number[] }> {
  const groups = new Map<string, Set<number>>();
  for (const item of report.cases) {
    if (caseLanguage(item) !== language || item.event_shape === null ||
      (!includeNoop && isNoopCase(item)) || (!includeDiscarded && hasDiscardedCalls(item))) continue;
    if (!groups.has(item.event_shape)) groups.set(item.event_shape, new Set());
    groups.get(item.event_shape)!.add(item.threads);
  }
  const preferred = ['empty', 'u8', 'u64', 'short-string', 'long-string', 'all'];
  return [...groups].sort(([a], [b]) => {
    const aIndex = preferred.indexOf(a);
    const bIndex = preferred.indexOf(b);
    return (aIndex < 0 ? preferred.length : aIndex) - (bIndex < 0 ? preferred.length : bIndex) || a.localeCompare(b);
  }).map(([name, threads]) => ({ name, threads: [...threads].sort((a, b) => a - b) }));
}
