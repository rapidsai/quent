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

  it('reports local failures with exit code 1 without exposing database tokens', async () => {
    const write = vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    await runDoctor(
      ['--db-run', 'run-1', '--json'],
      runtime({
        nodeVersion: '22.0.0',
        environment: { QUENT_OPEN_TOKEN: 'secret-value' },
      })
    );

    const output = String(write.mock.calls[0]![0]);
    expect(output).not.toContain('secret-value');
    expect(JSON.parse(output).data.healthy).toBe(false);
    expect(process.exitCode).toBe(1);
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
