// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { readdir, readFile, stat } from 'node:fs/promises';
import path from 'node:path';

export function caseKey(value) {
  return JSON.stringify([value.language ?? 'rust', value.implementation, value.exporter, value.event_shape, value.threads]);
}

function validImplementation(value) {
  if (typeof value === 'string') return value.length > 0;
  return value && typeof value === 'object' && !Array.isArray(value) &&
    Object.keys(value).length === 1 && Array.isArray(value.quent) && value.quent.length === 2 &&
    ['tokio', 'per-thread'].includes(value.quent[0]) && ['std', 'quanta'].includes(value.quent[1]);
}

export function validateReport(report) {
  if (!report || typeof report !== 'object' || !report.system || !Array.isArray(report.cases) || !report.cases.length) {
    throw new Error('report needs system and cases');
  }
  if (!Number.isSafeInteger(report.system.captured_at_unix_seconds) || report.system.captured_at_unix_seconds < 0) {
    throw new Error('report needs a valid capture time');
  }
  if (typeof report.system.os !== 'string' || typeof report.system.architecture !== 'string' ||
      !(report.system.cpu_model === null || typeof report.system.cpu_model === 'string') ||
      !(report.system.available_cpu_count === null ||
        (Number.isSafeInteger(report.system.available_cpu_count) && report.system.available_cpu_count > 0)) ||
      !(report.system.build_profile === null || typeof report.system.build_profile === 'string')) {
    throw new Error('report needs valid system metadata');
  }
  const hasLatency = report.cases[0]?.latency != null;
  const keys = new Set();
  for (const item of report.cases) {
    if (!item || typeof item !== 'object' || !validImplementation(item.implementation) ||
        !(item.language === undefined || ['rust', 'cpp', 'python'].includes(item.language)) ||
        !Number.isSafeInteger(item.threads) || item.threads < 1 ||
        (hasLatency ? !item.latency || 'throughput' in item : !item.throughput || 'latency' in item)) {
      throw new Error('invalid case or missing measurement');
    }
    const { latency } = item;
    if (hasLatency && (!Number.isSafeInteger(latency.num_batches) || latency.num_batches < 1 ||
        !Number.isSafeInteger(latency.batch_size) || latency.batch_size < 1 ||
        !Number.isFinite(latency.average_ns_per_iteration) || latency.average_ns_per_iteration < 0 ||
        !Array.isArray(latency.thread_batch_elapsed_ns) ||
        latency.thread_batch_elapsed_ns.length !== item.threads ||
        latency.thread_batch_elapsed_ns.some((thread) => !Array.isArray(thread) ||
          thread.length !== latency.num_batches ||
          thread.some((duration) => !Number.isSafeInteger(duration) || duration < 0)))) {
      throw new Error('invalid case or batch timing');
    }
    if (!(item.exporter === null || typeof item.exporter === 'string') ||
        !(item.event_shape === null || typeof item.event_shape === 'string') ||
        (item.event_shape === null && item.exporter !== null)) {
      throw new Error('cases need a valid event shape and optional exporter');
    }
    if (!hasLatency) {
      const { events, bursts } = item.throughput;
      const first = report.cases[0];
      if (!item.exporter || item.exporter === 'noop' ||
          !Number.isSafeInteger(events) || events <= 0 || events % item.threads !== 0 ||
          events / item.threads !== first.throughput.events / first.threads ||
          !Array.isArray(bursts) || !bursts.length || bursts.length !== first.throughput.bursts.length ||
          bursts.some((burst) => !Number.isSafeInteger(burst?.bytes) || burst.bytes <= 0 ||
            !Number.isSafeInteger(burst.elapsed_ns) || burst.elapsed_ns <= 0)) {
        throw new Error('invalid file export throughput');
      }
    }
    const key = caseKey(item);
    if (keys.has(key)) throw new Error('duplicate case');
    keys.add(key);
  }
  return report;
}

export async function readReports(directory, warn = () => {}, cache = new Map()) {
  let entries;
  try {
    entries = await readdir(directory, { withFileTypes: true });
  } catch (error) {
    if (error.code === 'ENOENT') return [];
    throw error;
  }
  const names = new Set(entries.filter((entry) => entry.isFile() && entry.name.endsWith('.json')).map((entry) => entry.name));
  for (const name of cache.keys()) {
    if (!names.has(name)) cache.delete(name);
  }
  const reports = await Promise.all(entries.filter((entry) => entry.isFile() && entry.name.endsWith('.json'))
    .map(async (entry) => {
      const file = path.join(directory, entry.name);
      try {
        const metadata = await stat(file);
        const version = `${metadata.size}-${metadata.mtimeMs}`;
        if (cache.get(entry.name)?.version === version) return cache.get(entry.name);
        const content = await readFile(file, 'utf8');
        const result = { name: entry.name, file, version, report: validateReport(JSON.parse(content)) };
        cache.set(entry.name, result);
        return result;
      } catch (error) {
        warn(`${entry.name}: ${error.message}`);
        return null;
      }
    }));
  return reports.filter(Boolean).sort((a, b) =>
    b.report.system.captured_at_unix_seconds - a.report.system.captured_at_unix_seconds ||
    b.name.localeCompare(a.name));
}

export function selectLatestReports(reports) {
  const selected = {};
  for (const entry of reports) {
    const kind = entry.report.cases[0].latency ? 'latency' : 'throughput';
    selected[kind] ??= entry;
  }
  return selected;
}
