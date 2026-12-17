// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { afterEach, describe, expect, it, vi } from 'vitest';
import * as askSelection from './askSelection';
import { setNonInteractive } from './cliContext';
import { classifyCliError } from './cliErrors';
import { enginesCommand, queriesCommand } from './discoveryCommands';
import type { QuentOpenDbHandle } from './quentOpenDb';
import {
  withQuerySources,
  withReusableQuerySources,
  type QuerySourceRuntime,
} from './querySources';

afterEach(() => {
  setNonInteractive(false);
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
      schemaVersion: 3,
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

  it('passes the database session signal to both selectors', async () => {
    const api = {
      fetchListEngines: vi.fn().mockResolvedValue({ items: [{ id: 'engine-1' }] }),
      fetchListQueries: vi.fn().mockResolvedValue({ items: [] }),
      fetchQueryBundle: vi.fn(),
      fetchEntityList: vi.fn(),
    };
    const select = vi
      .fn<askSelection.SelectFromList>()
      .mockResolvedValueOnce('6647')
      .mockResolvedValueOnce('engine-1');
    vi.spyOn(askSelection, 'createTerminalSelector').mockReturnValue(select);
    captureStdout();

    await withReusableQuerySources(() =>
      withQuerySources(
        { 'api-base': 'http://local.test/api', 'db-run': ['6647'] },
        vi.fn(),
        async ({ signal }) => {
          await queriesCommand.run([]);

          expect(select).toHaveBeenNthCalledWith(
            1,
            'Select a query source',
            expect.any(Array),
            signal
          );
          expect(select).toHaveBeenNthCalledWith(2, 'Select an engine', expect.any(Array), signal);
        },
        {
          createApi: () => api,
          launch: vi.fn().mockResolvedValue([
            {
              run: '6647',
              viewers: [{ label: 'viewer', apiBaseUrl: 'http://viewer.test/api' }],
              stop: vi.fn(),
            },
          ]),
          stop: vi.fn().mockResolvedValue(undefined),
        }
      )
    );
  });

  it('requires an explicit engine before issuing a JSON or non-interactive query request', async () => {
    const fetchMock = vi.fn();
    vi.stubGlobal('fetch', fetchMock);

    await expect(queriesCommand.run(['--json'])).rejects.toMatchObject({
      code: 'missing_selection',
      message: expect.stringContaining('JSON mode requires explicit --engine'),
    });
    setNonInteractive(true);
    await expect(queriesCommand.run([])).rejects.toMatchObject({
      code: 'missing_selection',
      message: expect.stringContaining('Non-interactive mode requires explicit --engine'),
    });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('rejects --db without --db-run in JSON queries mode before opening a prompt', async () => {
    const fetchMock = vi.fn();
    vi.stubGlobal('fetch', fetchMock);

    await expect(
      queriesCommand.run(['--engine', 'engine-1', '--db', '--json'])
    ).rejects.toMatchObject({
      code: 'missing_selection',
      message: 'JSON mode requires explicit --db-run values instead of --db.',
    });
    await expect(
      queriesCommand.run(['--engine', 'engine-1', '--db', '--db-run', '   ', '--json'])
    ).rejects.toMatchObject({
      code: 'missing_selection',
      message: 'JSON mode requires explicit --db-run values instead of --db.',
    });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('reports unreachable sources on stderr and still prints engines from healthy sources', async () => {
    const handle: QuentOpenDbHandle = {
      run: '6647',
      viewers: [{ label: 'viewer', apiBaseUrl: 'http://viewer.test/api' }],
      stop: vi.fn(),
    };
    const runtime: QuerySourceRuntime = {
      launch: vi.fn().mockResolvedValue([handle]),
      stop: vi.fn().mockResolvedValue(undefined),
    };
    vi.stubGlobal(
      'fetch',
      vi.fn(async (input: string | URL) => {
        const url = String(input);
        if (url.startsWith('http://local.test/api')) {
          throw new Error('connect ECONNREFUSED');
        }
        return jsonResponse({
          items: [{ id: 'db-engine', instance_name: 'Database Engine' }],
          initial_group_by_attribute: null,
        });
      })
    );
    const stdout = captureStdout();
    const stderr = vi.spyOn(process.stderr, 'write').mockImplementation(() => true);

    await withReusableQuerySources(async () => {
      await withQuerySources(
        { 'api-base': 'http://local.test/api', 'db-run': ['6647'] },
        vi.fn(),
        async () => {
          await enginesCommand.run(['--json']);
        },
        runtime
      );
    });

    expect(stderr).toHaveBeenCalledWith(
      expect.stringContaining('source "local" (local): connect ECONNREFUSED')
    );
    expect(JSON.parse(String(stdout.mock.calls[0]![0])).data).toEqual([
      {
        sourceId: '6647',
        sourceLabel: 'db 6647',
        id: 'db-engine',
        instance_name: 'Database Engine',
      },
    ]);
  });

  it('includes the failing source label when every selected source fails', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('connect ECONNREFUSED')));

    await expect(
      enginesCommand.run(['--api-base', 'http://local.test/api', '--json'])
    ).rejects.toThrow('source "local" (local): connect ECONNREFUSED');
  });

  it.each([
    [401, 'trust_auth'],
    [403, 'trust_auth'],
    [503, 'connectivity'],
    [404, 'internal'],
  ])(
    'preserves HTTP %i classification through the engines failure summary',
    async (status, code) => {
      vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(null, { status })));

      const error = await enginesCommand
        .run(['--api-base', 'http://local.test/api', '--json'])
        .catch((error: unknown) => error);
      expect(classifyCliError(error)).toMatchObject({
        code,
        message: expect.stringContaining(`source "local" (local): API Error: ${status}`),
      });
    }
  );

  it.each(['network', 'distrust'])('reports unknown source "%s" as a usage error', async source => {
    const fetch = vi.fn();
    vi.stubGlobal('fetch', fetch);
    await expect(
      enginesCommand.run(['--api-base', 'http://local.test/api', '--source', source, '--json'])
    ).rejects.toMatchObject({ code: 'usage' });
    expect(fetch).not.toHaveBeenCalled();
  });

  it('prints readable source IDs in human engines output for multi-viewer runs', async () => {
    const handle: QuentOpenDbHandle = {
      run: '6647',
      viewers: [
        { label: 'query-engine-a — 2 context(s)', apiBaseUrl: 'http://first.test/api' },
        { label: 'query-engine-b — 1 context(s)', apiBaseUrl: 'http://second.test/api' },
      ],
      stop: vi.fn(),
    };
    const runtime: QuerySourceRuntime = {
      launch: vi.fn().mockResolvedValue([handle]),
      stop: vi.fn().mockResolvedValue(undefined),
    };
    vi.stubGlobal(
      'fetch',
      vi.fn(async () =>
        jsonResponse({
          items: [{ id: 'engine-1', instance_name: 'Engine 1' }],
          initial_group_by_attribute: null,
        })
      )
    );
    const stdout = captureStdout();

    await withReusableQuerySources(async () => {
      await withQuerySources(
        { 'db-run': ['6647'] },
        vi.fn(),
        async () => {
          await enginesCommand.run([]);
        },
        runtime
      );
    });

    const output = String(stdout.mock.calls[0]![0]);
    expect(output).toContain(
      'Engines from db 6647 · query-engine-a — 2 context(s) [6647#query-engine-a]'
    );
    expect(output).toContain(
      'Engines from db 6647 · query-engine-b — 1 context(s) [6647#query-engine-b]'
    );
  });
});
