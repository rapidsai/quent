// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { SelectFromList } from './askSelection';
import { setNonInteractive } from './cliContext';
import { classifyCliError } from './cliErrors';
import type { QuentOpenDbHandle } from './quentOpenDb';
import {
  createHttpQuerySourceApi,
  databaseQuerySources,
  resolveDatabaseRunIds,
  selectQuerySource,
  withQuerySources,
  withReusableQuerySources,
  type QuerySource,
  type QuerySourceApi,
  type QuerySourceRuntime,
} from './querySources';

const api = {} as QuerySourceApi;

afterEach(() => {
  setNonInteractive(false);
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function sources(): QuerySource[] {
  return [
    { id: 'local', label: 'local', api },
    { id: '6647', label: 'db 6647', api },
  ];
}

describe('query sources', () => {
  beforeEach(() => {
    vi.stubEnv('QUENT_API_BASE_URL', undefined);
  });

  it.each([
    [400, 'usage', 2, 'API Error: 400'],
    [404, 'usage', 2, 'Query "query-1" was not found for engine "engine-1".'],
    [500, 'connectivity', 5, 'API Error: 500'],
  ])('classifies query bundle HTTP %i', async (status, code, exitCode, message) => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(null, { status })));
    const api = createHttpQuerySourceApi('http://local.test/api');
    const error = await api
      .fetchQueryBundle('engine-1', 'query-1')
      .catch((error: unknown) => error);
    expect(classifyCliError(error)).toEqual({ code, exitCode, message });
  });

  it('rejects interactive database selection in non-interactive mode', async () => {
    setNonInteractive(true);
    const input = vi.fn();

    await expect(resolveDatabaseRunIds({ db: true }, input)).rejects.toMatchObject({
      code: 'missing_selection',
    });
    expect(input).not.toHaveBeenCalled();
  });

  it('resolves an explicit source without prompting', async () => {
    const select = vi.fn<SelectFromList>();

    await expect(selectQuerySource(sources(), '6647', select)).resolves.toMatchObject({
      id: '6647',
    });
    expect(select).not.toHaveBeenCalled();
  });

  it('prompts with every available source', async () => {
    const select = vi.fn<SelectFromList>().mockResolvedValue('6647');

    await expect(selectQuerySource(sources(), undefined, select)).resolves.toMatchObject({
      id: '6647',
    });
    expect(select).toHaveBeenCalledWith('Select a query source', [
      { value: 'local', label: 'local' },
      { value: '6647', label: 'db 6647' },
    ]);
  });

  it('registers every viewer produced by database runs with readable, disambiguated IDs', () => {
    const handles: QuentOpenDbHandle[] = [
      {
        run: '6647',
        viewers: [
          { label: 'query-engine-a — 2 context(s)', apiBaseUrl: 'http://first.test/api' },
          { label: 'query-engine-b — 1 context(s)', apiBaseUrl: 'http://second.test/api' },
        ],
        stop: vi.fn(),
      },
      {
        run: '6753',
        viewers: [{ label: 'only viewer', apiBaseUrl: 'http://third.test/api' }],
        stop: vi.fn(),
      },
      {
        run: '6800',
        viewers: [
          { label: 'duplicate viewer — 1 context(s)', apiBaseUrl: 'http://dup1.test/api' },
          { label: 'duplicate viewer — 2 context(s)', apiBaseUrl: 'http://dup2.test/api' },
        ],
        stop: vi.fn(),
      },
    ];

    const registered = databaseQuerySources(handles).map(source => ({
      id: source.id,
      label: source.label,
    }));
    expect(registered).toEqual([
      { id: '6647#query-engine-a', label: 'db 6647 · query-engine-a — 2 context(s)' },
      { id: '6647#query-engine-b', label: 'db 6647 · query-engine-b — 1 context(s)' },
      { id: '6753', label: 'db 6753' },
      { id: '6800#duplicate-viewer', label: 'db 6800 · duplicate viewer — 1 context(s)' },
      { id: '6800#duplicate-viewer-2', label: 'db 6800 · duplicate viewer — 2 context(s)' },
    ]);

    const reversed = databaseQuerySources([
      { ...handles[0]!, viewers: [...handles[0]!.viewers].reverse() },
    ]);
    expect(new Map(reversed.map(source => [source.label, source.id]))).toEqual(
      new Map(registered.slice(0, 2).map(source => [source.label, source.id]))
    );
  });

  it('starts database viewers and always stops them after use', async () => {
    const handle: QuentOpenDbHandle = {
      run: '6647',
      viewers: [{ label: 'viewer', apiBaseUrl: 'http://viewer.test/api' }],
      stop: vi.fn(),
    };
    const runtime: QuerySourceRuntime = {
      launch: vi.fn().mockResolvedValue([handle]),
      stop: vi.fn().mockResolvedValue(undefined),
    };
    const input = vi.fn();

    await expect(
      withQuerySources(
        { 'db-run': ['6647'], json: true },
        input,
        async session => session.sources.map(source => source.id),
        runtime
      )
    ).resolves.toEqual(['6647']);
    expect(input).not.toHaveBeenCalled();
    expect(runtime.launch).toHaveBeenCalledWith(
      ['6647'],
      expect.objectContaining({ interactive: false })
    );
    expect(runtime.stop).toHaveBeenCalledWith([handle]);
  });

  it.each([
    { reusable: false, secondInterrupt: false },
    { reusable: true, secondInterrupt: false },
    { reusable: false, secondInterrupt: true },
    { reusable: true, secondInterrupt: true },
  ])(
    'handles viewer cleanup (reusable: $reusable, second interrupt: $secondInterrupt)',
    async ({ reusable, secondInterrupt }) => {
      const previousExitCode = process.exitCode;
      const previousInterrupts = process.listeners('SIGINT');
      const kill = vi.spyOn(process, 'kill').mockReturnValue(true);
      const forceExit = vi.spyOn(process, 'exit').mockImplementation(() => {
        throw new Error('Forced exit');
      });
      let finishCleanup!: () => void;
      const cleanup = new Promise<void>(resolve => {
        finishCleanup = resolve;
      });
      const handle: QuentOpenDbHandle = {
        run: '6647',
        viewers: [{ label: 'viewer', apiBaseUrl: 'http://viewer.test/api' }],
        stop: vi.fn(),
      };
      const stop = vi.fn(() => cleanup);
      const runtime = { launch: vi.fn().mockResolvedValue([handle]), stop };
      const run = () =>
        withQuerySources({ 'db-run': ['6647'] }, vi.fn(), async () => undefined, runtime);
      const running = reusable ? withReusableQuerySources(run) : run();

      try {
        await vi.waitFor(() => expect(stop).toHaveBeenCalledExactlyOnceWith([handle]));
        const interrupt = process.listeners('SIGINT').find(fn => !previousInterrupts.includes(fn));
        expect(interrupt).toBeDefined();
        interrupt!('SIGINT');

        expect(process.exitCode).toBe(130);
        expect(forceExit).not.toHaveBeenCalled();
        if (secondInterrupt) {
          expect(() => interrupt!('SIGINT')).toThrow('Forced exit');
          expect(forceExit).toHaveBeenCalledExactlyOnceWith(130);
        }
        expect(stop).toHaveBeenCalledOnce();
        expect(kill).not.toHaveBeenCalled();
      } finally {
        finishCleanup();
        try {
          await running;
        } finally {
          process.exitCode = previousExitCode;
        }
      }

      expect(process.listeners('SIGINT')).toEqual(previousInterrupts);
      if (reusable) {
        expect(kill).toHaveBeenCalledExactlyOnceWith(process.pid, 'SIGINT');
      } else {
        expect(kill).not.toHaveBeenCalled();
      }
    }
  );

  it('keeps local and Benchmarking API options distinct', async () => {
    const handle: QuentOpenDbHandle = {
      run: '6647',
      viewers: [{ label: 'viewer', apiBaseUrl: 'http://viewer.test/api' }],
      stop: vi.fn(),
    };
    const runtime: QuerySourceRuntime = {
      launch: vi.fn().mockResolvedValue([handle]),
      stop: vi.fn().mockResolvedValue(undefined),
    };

    await expect(
      withQuerySources(
        {
          'api-base': 'http://local.test/api',
          'db-api-base-url': 'https://benchmark.test',
          'db-run': ['6647'],
        },
        vi.fn(),
        async session => session.sources.map(source => source.id),
        runtime
      )
    ).resolves.toEqual(['local', '6647']);
    expect(runtime.launch).toHaveBeenCalledWith(
      ['6647'],
      expect.objectContaining({ apiBaseUrl: 'https://benchmark.test' })
    );
  });

  it('reuses database viewers across commands and stops them after the session', async () => {
    const handle: QuentOpenDbHandle = {
      run: '6647',
      viewers: [{ label: 'viewer', apiBaseUrl: 'http://viewer.test/api' }],
      stop: vi.fn(),
    };
    const runtime: QuerySourceRuntime = {
      launch: vi.fn().mockResolvedValue([handle]),
      stop: vi.fn().mockResolvedValue(undefined),
    };
    const sessions: QuerySource[][] = [];

    await withReusableQuerySources(async () => {
      await withQuerySources(
        { 'db-run': ['6647'] },
        vi.fn(),
        async session => {
          sessions.push(session.sources);
        },
        runtime
      );
      await withQuerySources(
        {},
        vi.fn(),
        async session => {
          sessions.push(session.sources);
        },
        runtime
      );

      expect(runtime.stop).not.toHaveBeenCalled();
    });

    expect(runtime.launch).toHaveBeenCalledTimes(1);
    expect(sessions).toHaveLength(2);
    expect(sessions[1]).toBe(sessions[0]);
    expect(runtime.stop).toHaveBeenCalledOnce();
    expect(runtime.stop).toHaveBeenCalledWith([handle]);
  });

  it('rejects source overrides inside an active reusable session', async () => {
    const handle: QuentOpenDbHandle = {
      run: '6647',
      viewers: [{ label: 'viewer', apiBaseUrl: 'http://viewer.test/api' }],
      stop: vi.fn(),
    };
    const runtime: QuerySourceRuntime = {
      launch: vi.fn().mockResolvedValue([handle]),
      stop: vi.fn().mockResolvedValue(undefined),
    };

    await withReusableQuerySources(async () => {
      await withQuerySources({ 'db-run': ['6647'] }, vi.fn(), async () => undefined, runtime);

      await expect(
        withQuerySources({ 'db-run': ['6753'] }, vi.fn(), async () => undefined, runtime)
      ).rejects.toThrow('Cannot pass --db-run inside an active session');

      await expect(
        withQuerySources(
          { 'api-base': 'http://other.test/api' },
          vi.fn(),
          async () => undefined,
          runtime
        )
      ).rejects.toThrow('Cannot pass --api-base inside an active session');
    });

    expect(runtime.launch).toHaveBeenCalledTimes(1);
    expect(runtime.stop).toHaveBeenCalledOnce();
  });

  it('keeps SIGINT, SIGTERM, and SIGHUP listeners installed until viewer shutdown finishes', async () => {
    const baseSigint = process.listenerCount('SIGINT');
    const baseSigterm = process.listenerCount('SIGTERM');
    const baseSighup = process.listenerCount('SIGHUP');
    let countsDuringStop: [number, number, number] | undefined;
    const handle: QuentOpenDbHandle = {
      run: '6647',
      viewers: [{ label: 'viewer', apiBaseUrl: 'http://viewer.test/api' }],
      stop: vi.fn(),
    };
    const runtime: QuerySourceRuntime = {
      launch: vi.fn().mockResolvedValue([handle]),
      stop: vi.fn(async () => {
        countsDuringStop = [
          process.listenerCount('SIGINT'),
          process.listenerCount('SIGTERM'),
          process.listenerCount('SIGHUP'),
        ];
      }),
    };

    await withQuerySources({ 'db-run': ['6647'] }, vi.fn(), async () => undefined, runtime);

    expect(countsDuringStop).toEqual([baseSigint + 1, baseSigterm + 1, baseSighup + 1]);
    expect(process.listenerCount('SIGINT')).toBe(baseSigint);
    expect(process.listenerCount('SIGTERM')).toBe(baseSigterm);
    expect(process.listenerCount('SIGHUP')).toBe(baseSighup);

    countsDuringStop = undefined;
    await withReusableQuerySources(async () => {
      await withQuerySources({ 'db-run': ['6647'] }, vi.fn(), async () => undefined, runtime);
    });

    expect(countsDuringStop).toEqual([baseSigint + 1, baseSigterm + 1, baseSighup + 1]);
    expect(process.listenerCount('SIGINT')).toBe(baseSigint);
    expect(process.listenerCount('SIGTERM')).toBe(baseSigterm);
    expect(process.listenerCount('SIGHUP')).toBe(baseSighup);
  });

  it('aborts and stops database viewers on SIGHUP', async () => {
    const previousExitCode = process.exitCode;
    const existingListeners = new Set(process.listeners('SIGHUP'));
    const handle: QuentOpenDbHandle = {
      run: '6647',
      viewers: [{ label: 'viewer', apiBaseUrl: 'http://viewer.test/api' }],
      stop: vi.fn(),
    };
    const runtime: QuerySourceRuntime = {
      launch: vi.fn().mockResolvedValue([handle]),
      stop: vi.fn().mockResolvedValue(undefined),
    };

    try {
      await withQuerySources(
        { 'db-run': ['6647'] },
        vi.fn(),
        async session => {
          const added = process
            .listeners('SIGHUP')
            .find(listener => !existingListeners.has(listener));
          expect(added).toBeDefined();
          (added as () => void)();
          expect(session.signal.aborted).toBe(true);
        },
        runtime
      );

      expect(process.exitCode).toBe(129);
      expect(runtime.stop).toHaveBeenCalledWith([handle]);
    } finally {
      process.exitCode = previousExitCode;
    }
  });
});
