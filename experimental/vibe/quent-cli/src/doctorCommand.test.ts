// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { afterEach, describe, expect, it, vi } from 'vitest';
import { runDoctor, type DoctorRuntime } from './doctorCommand';

function runtime(overrides: Partial<DoctorRuntime> = {}): DoctorRuntime {
  return {
    nodeVersion: '24.11.0',
    environment: {},
    canAccess: async () => true,
    fetch: async () => new Response('{}'),
    ...overrides,
  };
}

describe('doctor command', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    process.exitCode = undefined;
  });

  it('checks an explicitly configured local API', async () => {
    vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    const checks = await runDoctor(['--api-base', 'http://quent.test/api', '--json'], runtime());

    expect(checks).toContainEqual({
      id: 'local-api',
      status: 'ok',
      message: 'Local API is reachable at http://quent.test/api.',
    });
    expect(process.exitCode).toBeUndefined();
  });

  it('reports local runtime failures with exit code 1', async () => {
    vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    await runDoctor(['--json'], runtime({ nodeVersion: '22.0.0' }));

    expect(process.exitCode).toBe(1);
  });

  it('probes the Benchmarking API once with the configured token without exposing it', async () => {
    const write = vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    const fetch = vi.fn(async () => new Response('{}'));
    const checks = await runDoctor(
      [
        '--db-run',
        'run-1',
        '--db-run',
        'run-2',
        '--db-api-base-url',
        'https://bench.test/base/',
        '--json',
      ],
      runtime({
        environment: {
          QUENT_OPEN_API_BASE_URL: 'https://unused.test',
          QUENT_OPEN_TOKEN: 'secret-value',
        },
        fetch,
      })
    );

    expect(fetch).toHaveBeenCalledExactlyOnceWith(
      'https://bench.test/base/api/benchmark-runs/?limit=1',
      expect.objectContaining({
        headers: { Authorization: 'Bearer secret-value' },
        redirect: 'manual',
        signal: expect.any(AbortSignal),
      })
    );
    expect(checks).toContainEqual(expect.objectContaining({ id: 'database-api', status: 'ok' }));
    expect(write.mock.calls[0]![0]).not.toContain('secret-value');
    expect(process.exitCode).toBeUndefined();
  });

  it.each([
    ['no credentials', {}],
    ['a URL only', { QUENT_OPEN_API_BASE_URL: 'https://bench.test' }],
    ['a token only', { QUENT_OPEN_TOKEN: 'secret-value' }],
  ])('skips the Benchmarking API probe with %s', async (_label, environment) => {
    const write = vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    const stderr = vi.spyOn(process.stderr, 'write').mockReturnValue(true);
    const fetch = vi.fn();
    await runDoctor(['--db-run', 'run-1', '--json'], runtime({ fetch, environment }));

    expect(fetch).not.toHaveBeenCalled();
    expect(JSON.parse(String(write.mock.calls[0]![0])).data).toMatchObject({
      healthy: true,
      checks: expect.arrayContaining([
        expect.objectContaining({ id: 'database-api', status: 'skip' }),
      ]),
    });
    expect(stderr).not.toHaveBeenCalled();
    expect(process.exitCode).toBeUndefined();
  });

  it.each([
    [200, undefined],
    [302, 5],
    [401, 4],
    [403, 4],
    [503, 5],
  ])('reports Benchmarking API HTTP %i with exit code %s', async (status, exitCode) => {
    vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    const fetch = vi.fn(async () => new Response(null, { status }));
    await runDoctor(
      ['--db-run', 'run-1', '--db-token', 'secret-value'],
      runtime({ fetch, environment: { QUENT_OPEN_API_BASE_URL: 'https://bench.test' } })
    );

    expect(fetch).toHaveBeenCalledExactlyOnceWith(
      'https://bench.test/api/benchmark-runs/?limit=1',
      expect.objectContaining({ headers: { Authorization: 'Bearer secret-value' } })
    );
    expect(process.exitCode).toBe(exitCode);
  });

  it('reports Benchmarking API network failures without printing request details', async () => {
    const write = vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    const stderr = vi.spyOn(process.stderr, 'write').mockReturnValue(true);
    const fetch = vi.fn().mockRejectedValue(new Error('connection error with private details'));
    const checks = await runDoctor(
      ['--db-run', 'run-1', '--db-token', 'secret-value', '--json'],
      runtime({ fetch, environment: { QUENT_OPEN_API_BASE_URL: 'https://bench.test' } })
    );

    expect(checks).toContainEqual({
      id: 'database-api',
      status: 'fail',
      message: 'Benchmarking API is unreachable.',
    });
    expect(write.mock.calls[0]![0]).not.toContain('private details');
    expect(JSON.parse(String(write.mock.calls[0]![0])).data.healthy).toBe(false);
    expect(stderr).not.toHaveBeenCalled();
    expect(process.exitCode).toBe(5);
  });

  it('reports unreachable local API with connectivity exit code 5', async () => {
    vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    await runDoctor(
      ['--api-base', 'http://quent.test/api', '--json'],
      runtime({
        fetch: async () => {
          throw new Error('connect ECONNREFUSED');
        },
      })
    );

    expect(process.exitCode).toBe(5);
  });
});
