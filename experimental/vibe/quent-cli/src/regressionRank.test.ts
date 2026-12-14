// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { Query } from '@quent/utils';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { withQuerySources, withReusableQuerySources, type QuerySourceApi } from './querySources';
import { regressionRankCommand } from './regressionRank';

function query(id: string, start: number, completed: number): Query {
  return {
    id,
    instance_name: id,
    custom_attributes: [],
    start_unix_ns: BigInt(start),
    planning_s: 0,
    executing_s: 0,
    completed_s: completed,
  };
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe('regression-rank command', () => {
  it('ranks two explicit engine catalogs and preserves source metadata', async () => {
    const api: QuerySourceApi = {
      fetchListEngines: vi.fn(),
      fetchQueryBundle: vi.fn(),
      fetchBulkTimelines: vi.fn(),
      fetchEntityList: vi.fn(),
      fetchSingleTimeline: vi.fn(),
      fetchListQueries: vi.fn(async (engineId: string) => ({
        items:
          engineId === 'baseline'
            ? [query('b-warm', 1, 8), query('b-hot', 2, 2)]
            : [query('c-warm', 1, 8), query('c-hot', 2, 5)],
        initial_group_by_attribute: 'workload',
      })),
    };
    const write = vi.spyOn(process.stdout, 'write').mockImplementation(() => true);

    const args = [
      '--baseline-source',
      'local',
      '--baseline-engine',
      'baseline',
      '--candidate-source',
      'local',
      '--candidate-engine',
      'candidate',
      '--alignment',
      'sequence',
      '--executions-per-query',
      '2',
      '--warmup-count',
      '1',
      '--class',
      'hot',
      '--json',
    ];
    await withReusableQuerySources(() =>
      withQuerySources(
        { 'api-base': 'http://local.test/api' },
        vi.fn(),
        () => regressionRankCommand.run(args),
        { createApi: () => api, launch: vi.fn(), stop: vi.fn().mockResolvedValue(undefined) }
      )
    );

    const output = JSON.parse(String(write.mock.calls[0]![0]));
    expect(output.command).toBe('regression-rank');
    expect(output.data.sources).toEqual({
      baseline: {
        id: 'local',
        label: 'local',
        appBaseUrl: 'http://local.test',
        engineId: 'baseline',
      },
      candidate: {
        id: 'local',
        label: 'local',
        appBaseUrl: 'http://local.test',
        engineId: 'candidate',
      },
    });
    expect(output.data.catalogHints).toEqual({
      baseline: 'workload',
      candidate: 'workload',
    });
    expect(output.data.result.groups[0]).toMatchObject({
      alignmentKey: 'sequence:1',
      deltaSeconds: 3,
      shareOfPositiveRegression: 1,
    });
    expect(output.data.result.groups[0].executions).toHaveLength(2);
  });

  it('validates required and typed options before contacting sources and stays out of loop', async () => {
    const fetchMock = vi.fn();
    vi.stubGlobal('fetch', fetchMock);
    try {
      expect(regressionRankCommand.availableInLoop).toBe(false);
      expect(regressionRankCommand.promptsWhenOmitted).toEqual([]);

      await expect(
        regressionRankCommand.run([
          '--baseline-source',
          'local',
          '--candidate-source',
          'local',
          '--baseline-engine',
          'b',
          '--candidate-engine',
          'c',
          '--json',
        ])
      ).rejects.toMatchObject({ code: 'missing_selection' });

      await expect(
        regressionRankCommand.run([
          '--baseline-source',
          'local',
          '--candidate-source',
          'local',
          '--baseline-engine',
          'b',
          '--candidate-engine',
          'c',
          '--alignment',
          'bogus',
          '--json',
        ])
      ).rejects.toMatchObject({ code: 'usage' });

      await expect(
        regressionRankCommand.run([
          '--baseline-source',
          'local',
          '--candidate-source',
          'local',
          '--baseline-engine',
          'b',
          '--candidate-engine',
          'c',
          '--alignment',
          'sequence',
          '--executions-per-query',
          '2',
          '--class',
          'bogus',
          '--json',
        ])
      ).rejects.toMatchObject({ code: 'usage' });

      expect(fetchMock).not.toHaveBeenCalled();
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
