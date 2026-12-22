// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { readReports, selectLatestReports, validateReport } from '../scripts/reports.mjs';
import { availableLanguages, batchAverages, burstRates, byteRateScale, throughputRate, boxSummary, caseAxisLabel, caseLabel, discardedCallCount, plotCategory, plotLegend, implementationName, isNoopCase, payloadGroups, sortCasesByAverage } from '../src/report.ts';
import { jitterOffset } from '../src/jitter.ts';

function report(time, settings = {}) {
  return {
    system: { captured_at_unix_seconds: time, os: 'linux', architecture: 'x86_64',
      cpu_model: 'test CPU', available_cpu_count: 4, build_profile: 'release', ...settings.system },
    cases: [{ implementation: { quent: ['tokio', 'std'] }, exporter: 'noop', event_shape: 'empty', threads: 2,
      latency: {
        num_batches: 5, batch_size: 2, num_warmup_batches: 1, batch_pause_interval_us: 10,
        preflight_call: true, total_call_count: 10, discarded_call_count: 10,
        thread_batch_elapsed_ns: [[2, 4, 6, 8, 60], [2, 4, 6, 8, 60]],
        average_ns_per_iteration: 8,
        ...settings.latency,
      },
      ...settings.case }],
  };
}

test('batch averages and box plot values use one sample per batch across threads', () => {
  const item = report(1).cases[0];
  assert.deepEqual(batchAverages(item), [1, 2, 3, 4, 30]);
  assert.deepEqual(boxSummary(batchAverages(item)), {
    low: 1, q1: 2, median: 3, q3: 4, high: 4, outliers: [30],
  });
});

test('outlier jitter is stable and stays within the drawn box', () => {
  const offset = jitterOffset('latest:noop:30:0', 40, 5);
  assert.equal(jitterOffset('latest:noop:30:0', 40, 5), offset);
  assert.ok(Math.abs(offset) <= 17.5);
  const offsets = new Set(Array.from({ length: 100 }, (_, index) => jitterOffset(`point:${index}`, 40, 5)));
  assert.ok(Math.min(...offsets) < -13);
  assert.ok(Math.max(...offsets) > 13);
});

test('event grouping and labels include the implementation', () => {
  const value = report(1);
  const other = structuredClone(value.cases[0]);
  other.implementation = 'other-framework';
  other.exporter = null;
  value.cases.push(other);
  assert.equal(validateReport(value), value);
  assert.deepEqual(payloadGroups(value), [{ name: 'empty', threads: [2] }]);
  assert.equal(caseLabel(value.cases[0]), 'Quent / noop');
  assert.equal(caseLabel(other), 'other-framework / default');
});

test('Quent implementation names use the derived channel and clock values', () => {
  for (const [channel, clock, expected] of [
    ['tokio', 'std', 'quent'],
    ['per-thread', 'std', 'quent-pt'],
    ['tokio', 'quanta', 'quent-quanta'],
    ['per-thread', 'quanta', 'quent-pt-quanta'],
  ]) {
    const implementation = { quent: [channel, clock] };
    assert.equal(implementationName(implementation), expected);
    assert.equal(validateReport(report(1, { case: { implementation } })).cases[0].implementation, implementation);
  }
});

test('language selection separates cases and accepts legacy Rust reports', () => {
  const value = report(1);
  const cpp = { ...value.cases[0], language: 'cpp' };
  const python = { ...value.cases[0], language: 'python', implementation: 'python-framework', event_shape: 'u8' };
  value.cases.push(cpp, python);
  assert.equal(validateReport(value), value);
  assert.deepEqual(availableLanguages(value), ['rust', 'cpp', 'python']);
  assert.deepEqual(payloadGroups(value, 'rust'), [{ name: 'empty', threads: [2] }]);
  assert.deepEqual(payloadGroups(value, 'cpp'), [{ name: 'empty', threads: [2] }]);
  assert.deepEqual(payloadGroups(value, 'cpp', false), []);
  assert.deepEqual(payloadGroups(value, 'python'), [{ name: 'u8', threads: [2] }]);
  assert.equal(caseLabel({ ...cpp, event_shape: null, exporter: null }), 'C++ / empty loop');
});

test('discarded cases can be filtered and marked', () => {
  const value = report(1);
  const current = report(1, { case: { implementation: 'current', exporter: 'file' },
    latency: { discarded_call_count: 3 } }).cases[0];
  const retained = report(1, { case: { implementation: 'retained', exporter: 'file', event_shape: 'u8' },
    latency: { discarded_call_count: 0 } }).cases[0];
  value.cases.push(current, retained);
  assert.equal(discardedCallCount(value.cases[0]), 10);
  assert.equal(discardedCallCount(current), 3);
  assert.equal(discardedCallCount(retained), 0);
  assert.equal(caseAxisLabel(current), '⚠ current / file');
  assert.equal(caseAxisLabel(value.cases[0]), '⚠ Quent / noop');
  assert.deepEqual(payloadGroups(value, 'rust', true, false), [{ name: 'u8', threads: [2] }]);
  assert.deepEqual(payloadGroups(value, 'rust', false, false), [{ name: 'u8', threads: [2] }]);
});

test('fully discarded cases receive noop treatment', () => {
  const value = report(1);
  const adapterNoop = { ...value.cases[0], implementation: 'fastrace', exporter: 'adapter-noop' };
  const discardedFile = { ...value.cases[0], implementation: 'slog-async', exporter: 'file',
    latency: { ...adapterNoop.latency, discarded_call_count: 2 } };
  const partialNoop = { ...adapterNoop, latency: { ...adapterNoop.latency, discarded_call_count: 5 } };
  const fullyDiscardedFile = { ...discardedFile, latency: adapterNoop.latency };
  value.cases.push(adapterNoop, discardedFile);
  assert.equal(isNoopCase(adapterNoop), true);
  assert.equal(isNoopCase(partialNoop), false);
  assert.equal(isNoopCase(discardedFile), false);
  assert.equal(isNoopCase(fullyDiscardedFile), true);
  assert.deepEqual(payloadGroups(value, 'rust', false).map((group) => group.name), ['empty']);
  assert.equal(payloadGroups({ ...value, cases: [value.cases[0], adapterNoop] }, 'rust', false).length, 0);
});

test('cases sort by average', () => {
  const slow = report(1).cases[0];
  const fast = { ...slow, implementation: 'other-framework', latency: { ...slow.latency, average_ns_per_iteration: 4 } };
  const tie = { ...slow, exporter: 'other' };
  assert.deepEqual(sortCasesByAverage([slow, tie, fast]), [fast, slow, tie]);
});

test('latency colors follow channels and throughput colors follow exporters', () => {
  const latency = report(1).cases[0];
  const perThread = { quent: ['per-thread', 'std'] };
  const tokio = plotCategory(latency);
  assert.equal(plotCategory({ ...latency, exporter: 'ndjson', implementation: { quent: ['tokio', 'quanta'] } }), tokio);
  assert.notEqual(plotCategory({ ...latency, implementation: perThread }).color, tokio.color);
  const cases = ['postcard', 'msgpack', 'ndjson'].map((exporter) => ({ ...throughputReport(1).cases[0], exporter }));
  const legend = plotLegend(cases);
  assert.equal(new Set(legend.map((entry) => entry.color)).size, 3);
  assert.deepEqual(plotLegend([...cases].reverse()), legend);
  assert.deepEqual(plotLegend([cases[1]]), [plotCategory(cases[1])]);
  assert.equal(plotCategory({ ...cases[0], implementation: perThread }), plotCategory(cases[0]));
  const emptyLoop = { ...latency, event_shape: null };
  assert.notEqual(plotCategory(emptyLoop).color, tokio.color);
  assert.deepEqual(plotLegend([latency, emptyLoop]), [tokio]);
  assert.deepEqual(plotLegend([emptyLoop]), []);
});

test('newest report is selected regardless of hardware and settings', () => {
  const latest = report(4);
  const wrongMachine = report(3, { system: { cpu_model: 'other CPU' } });
  const wrongSettings = report(2, { latency: { batch_size: 3 } });
  assert.equal(selectLatestReports([
    { report: latest }, { report: wrongMachine }, { report: wrongSettings },
  ]).latency.report, latest);
  assert.deepEqual(selectLatestReports([]), {});
});

test('incomplete report is skipped until it is valid', async () => {
  const directory = await mkdtemp(path.join(os.tmpdir(), 'quent-bench-plot-'));
  try {
    await writeFile(path.join(directory, 'old.json'), JSON.stringify(report(1)));
    await writeFile(path.join(directory, 'new.json'), '{');
    const warnings = [];
    assert.equal(selectLatestReports(await readReports(directory, (warning) => warnings.push(warning))).latency.name, 'old.json');
    assert.equal(warnings.length, 1);
    await writeFile(path.join(directory, 'new.json'), JSON.stringify(report(2)));
    assert.equal(selectLatestReports(await readReports(directory)).latency.name, 'new.json');
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});

test('standalone publication rejects missing or invalid throughput reports', async () => {
  const directory = await mkdtemp(path.join(os.tmpdir(), 'quent-bench-plot-'));
  try {
    await writeFile(path.join(directory, 'latency.json'), JSON.stringify(report(1)));
    const build = () => spawnSync(process.execPath, [
      path.resolve(import.meta.dirname, '../scripts/site.mjs'), 'build-single', '--require-both', '--results', directory,
    ], { encoding: 'utf8' });
    for (const invalid of [false, true]) {
      if (invalid) await writeFile(path.join(directory, 'throughput.json'), '{');
      const result = build();
      assert.equal(result.status, 1);
      assert.match(result.stderr, /Missing valid throughput report/);
    }
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});

test('invalid timing dimensions and duplicate cases are rejected', () => {
  const invalid = report(1);
  invalid.cases[0].latency.thread_batch_elapsed_ns[0].pop();
  assert.throws(() => validateReport(invalid), /invalid case/);
  const duplicate = report(1);
  duplicate.cases.push(structuredClone(duplicate.cases[0]));
  assert.throws(() => validateReport(duplicate), /duplicate case/);
  const invalidLanguage = report(1);
  invalidLanguage.cases[0].language = 'unknown';
  assert.throws(() => validateReport(invalidLanguage), /invalid case/);
  const invalidQuentOption = report(1);
  invalidQuentOption.cases[0].implementation.quent[1] = 'unknown';
  assert.throws(() => validateReport(invalidQuentOption), /invalid case/);
});

function throughputReport(time) {
  const input = report(time);
  input.cases = [{ implementation: 'quent', exporter: 'postcard', event_shape: 'empty', threads: 2,
    throughput: { events: 200, bursts: [{ bytes: 6400, elapsed_ns: 50000 }] } }];
  return input;
}

test('selects the newest report independently for each measurement', () => {
  const latency = { report: report(4) };
  const throughput = { report: throughputReport(3) };
  const older = [{ report: report(2) }, { report: throughputReport(1) }];
  assert.deepEqual(selectLatestReports([latency, throughput, ...older]), { latency, throughput });
});

test('file export throughput requires a complete burst and positive measurements', () => {
  const input = throughputReport(1);
  validateReport(input);
  const { throughput } = input.cases[0];
  for (const change of [{ events: 199 }, { bursts: [] }, { bursts: undefined },
    { bursts: [null] }, { bursts: [{ elapsed_ns: 5 }] },
    { bursts: [...throughput.bursts, { bytes: 1, elapsed_ns: 0 }] }]) {
    input.cases[0].throughput = { ...throughput, ...change };
    assert.throws(() => validateReport(input), /invalid file export throughput/);
  }
  input.cases[0] = { ...input.cases[0], exporter: 'noop', throughput };
  assert.throws(() => validateReport(input), /invalid file export throughput/);
});

test('throughput summarizes independent burst rates in either unit', () => {
  const input = throughputReport(1);
  const item = input.cases[0];
  item.throughput.bursts.push({ bytes: 5000, elapsed_ns: 100000 }, { bytes: 2000, elapsed_ns: 200000 });
  validateReport(input);
  const rates = burstRates(item, 'events/s');
  assert.deepEqual(rates, [4e6, 2e6, 1e6]);
  assert.equal(throughputRate(item, 'events/s'), 7e6 / 3);
  assert.equal(boxSummary(rates).median, 2e6);
  assert.deepEqual(burstRates(item, 'B/s'), [128e6, 50e6, 10e6]);
  assert.equal(throughputRate(item, 'B/s'), 188e6 / 3);
  const other = throughputReport(1).cases[0];
  other.event_shape = 'u64';
  input.cases.push(other);
  assert.throws(() => validateReport(input), /invalid file export throughput/);
});

test('reports require exactly one measurement kind', () => {
  const input = throughputReport(1);
  input.cases.push(report(1).cases[0]);
  assert.throws(() => validateReport(input), /missing measurement/);
  input.cases.pop();
  input.cases[0].latency = report(1).cases[0].latency;
  assert.throws(() => validateReport(input), /missing measurement/);
  delete input.cases[0].latency;
  delete input.cases[0].throughput;
  assert.throws(() => validateReport(input), /missing measurement/);
});

test('byte rates use decimal SI prefixes based on the fastest configuration', () => {
  const item = throughputReport(1).cases[0];
  item.throughput = { events: 100, bursts: [{ bytes: 750000, elapsed_ns: 500000 }] };
  assert.equal(throughputRate(item, 'B/s'), 1.5e9);
  assert.deepEqual(byteRateScale(999), { divisor: 1, unit: 'B/s' });
  assert.deepEqual(byteRateScale(1000), { divisor: 1e3, unit: 'kB/s' });
  assert.deepEqual(byteRateScale(999999999), { divisor: 1e6, unit: 'MB/s' });
  assert.deepEqual(byteRateScale(1.5e9), { divisor: 1e9, unit: 'GB/s' });
});
