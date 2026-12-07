// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { afterEach, describe, expect, it, vi } from 'vitest';
import { enginesCommand, queriesCommand } from './discoveryCommands';

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function captureStdout() {
  return vi.spyOn(process.stdout, 'write').mockImplementation(() => true);
}

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'content-type': 'application/json' },
  });
}

describe('agent discovery commands', () => {
  it('lists engines in a versioned, deterministic JSON envelope', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        jsonResponse({
          items: [
            { id: 'engine-z', instance_name: 'Zeta' },
            { id: 'engine-a', instance_name: 'Alpha' },
          ],
          initial_group_by_attribute: null,
        })
      )
    );
    const write = captureStdout();

    await enginesCommand.run(['--api-base', 'http://local.test/api', '--json']);

    expect(JSON.parse(String(write.mock.calls[0]![0]))).toEqual({
      schemaVersion: 2,
      command: 'engines',
      data: [
        { id: 'engine-a', instance_name: 'Alpha' },
        { id: 'engine-z', instance_name: 'Zeta' },
      ],
    });
  });

  it('lists every query for an engine', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        jsonResponse({
          items: [
            {
              id: 'query-1',
              instance_name: 'Daily report',
              custom_attributes: [{ key: 'workload', value: { String: 'Warehouse' } }],
            },
          ],
          initial_group_by_attribute: 'workload',
        })
      )
    );
    const write = captureStdout();

    await queriesCommand.run([
      '--api-base',
      'http://local.test/api',
      '--engine',
      'engine-1',
      '--json',
    ]);

    expect(JSON.parse(String(write.mock.calls[0]![0])).data).toEqual({
      engineId: 'engine-1',
      queries: [
        {
          id: 'query-1',
          instance_name: 'Daily report',
          custom_attributes: [{ key: 'workload', value: { String: 'Warehouse' } }],
        },
      ],
    });
  });

  it('falls back to legacy query-groups for local-only queries commands', async () => {
    const fetchMock = vi.fn(async (input: string | URL) => {
      const url = String(input);
      if (url.endsWith('/engines/engine-1/queries')) {
        return new Response('Not Found', { status: 404, statusText: 'Not Found' });
      }
      if (url.endsWith('/engines/engine-1/query-groups')) {
        return jsonResponse([{ id: 'group-1' }]);
      }
      if (url.endsWith('/engines/engine-1/query_group/group-1/queries')) {
        return jsonResponse([{ id: 'query-legacy', instance_name: 'Legacy query' }]);
      }
      throw new Error(`Unexpected URL: ${url}`);
    });
    vi.stubGlobal('fetch', fetchMock);
    const write = captureStdout();

    await queriesCommand.run([
      '--api-base',
      'http://local.test/api',
      '--engine',
      'engine-1',
      '--json',
    ]);

    expect(JSON.parse(String(write.mock.calls[0]![0])).data).toEqual({
      engineId: 'engine-1',
      queries: [{ id: 'query-legacy', instance_name: 'Legacy query' }],
    });
  });

  it('requires an explicit engine before issuing a JSON query request', async () => {
    const fetchMock = vi.fn();
    vi.stubGlobal('fetch', fetchMock);

    await expect(queriesCommand.run(['--json'])).rejects.toThrow(
      'JSON mode requires explicit --engine'
    );
    expect(fetchMock).not.toHaveBeenCalled();
  });
});
