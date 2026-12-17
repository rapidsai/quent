// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { ChildProcess, spawn } from 'node:child_process';
import { EventEmitter } from 'node:events';
import { PassThrough } from 'node:stream';
import { describe, expect, it, vi } from 'vitest';
import {
  createQuentOpenReadyTracker,
  launchQuentOpenDb,
  launchQuentOpenDbRuns,
  parseQuentOpenLine,
  quentOpenDbArguments,
  stopActiveQuentOpenDbChildren,
  stopQuentOpenDbChild,
  type QuentOpenDbHandle,
  type QuentOpenDbOptions,
} from './quentOpenDb';

function fakeChild(pid = 43210) {
  const stdout = new PassThrough();
  const stderr = new PassThrough();
  const child = Object.assign(new EventEmitter(), {
    exitCode: null,
    kill: vi.fn(),
    pid,
    signalCode: null,
    stderr,
    stdout,
  }) as unknown as ChildProcess & { stderr: PassThrough; stdout: PassThrough };
  return child;
}

const options: QuentOpenDbOptions = {
  apiBaseUrl: 'https://benchmark.test',
  interactive: false,
  token: 'secret-token',
  trust: ['github.com/rapidsai/*'],
  trustAll: false,
};

describe('quent-open database launcher', () => {
  it('parses viewer count and ready URLs', () => {
    expect(parseQuentOpenLine('discovered 3 context(s) -> 1 viewer(s)')).toEqual({
      viewerCount: 1,
    });
    expect(
      parseQuentOpenLine('ready: query-engine — 3 context(s)  http://127.0.0.1:49152/')
    ).toEqual({
      viewer: {
        label: 'query-engine — 3 context(s)',
        apiBaseUrl: 'http://127.0.0.1:49152/api',
      },
    });
    expect(parseQuentOpenLine('serving 2 viewer(s)')).toEqual({ viewerCount: 2 });
  });

  it('waits for every running viewer API', () => {
    const tracker = createQuentOpenReadyTracker();

    expect(tracker.consume('discovered 3 context(s) -> 2 viewer(s)')).toBeUndefined();
    expect(tracker.consume('serving 2 viewer(s)')).toBeUndefined();
    expect(
      tracker.consume('ready: query-engine-b — 1 context(s)  http://127.0.0.1:49153/')
    ).toBeUndefined();
    expect(
      tracker.consume('ready: query-engine-a — 2 context(s)  http://127.0.0.1:49152/')
    ).toEqual([
      {
        label: 'query-engine-a — 2 context(s)',
        apiBaseUrl: 'http://127.0.0.1:49152/api',
      },
      {
        label: 'query-engine-b — 1 context(s)',
        apiBaseUrl: 'http://127.0.0.1:49153/api',
      },
    ]);
  });

  it('settles after startup failures reduce the serving viewer count', () => {
    const tracker = createQuentOpenReadyTracker();

    expect(tracker.consume('discovered 3 context(s) -> 2 viewer(s)')).toBeUndefined();
    expect(
      tracker.consume('ready: query-engine-a — 2 context(s)  http://127.0.0.1:49152/')
    ).toBeUndefined();
    expect(tracker.consume('serving 1 viewer(s)')).toEqual([
      {
        label: 'query-engine-a — 2 context(s)',
        apiBaseUrl: 'http://127.0.0.1:49152/api',
      },
    ]);
  });

  it('keeps credentials out of spawned arguments', () => {
    const args = quentOpenDbArguments('6647', options);

    expect(args).toContain('6647');
    expect(args).toContain('github.com/rapidsai/*');
    expect(args.join(' ')).not.toContain(options.token);
    expect(args.join(' ')).not.toContain(options.apiBaseUrl);
  });

  it('does not spawn a database viewer after startup is cancelled', async () => {
    const controller = new AbortController();
    controller.abort();

    await expect(
      launchQuentOpenDb('6647', { ...options, signal: controller.signal })
    ).rejects.toMatchObject({ name: 'AbortError' });
  });

  it.skipIf(process.platform === 'win32')('stops the complete spawned process group', async () => {
    const child = fakeChild(43210);
    const kill = vi.spyOn(process, 'kill').mockImplementation((_pid, signal) => {
      queueMicrotask(() => child.emit('close', 0, signal));
      return true;
    });

    try {
      await stopQuentOpenDbChild(child);

      expect(kill).toHaveBeenCalledWith(-43210, 'SIGINT');
      expect(child.kill).not.toHaveBeenCalled();
    } finally {
      kill.mockRestore();
    }
  });

  it.skipIf(process.platform === 'win32')(
    'deduplicates concurrent stop calls and bounds the post-SIGKILL wait',
    async () => {
      const child = fakeChild(43211);
      const kill = vi.spyOn(process, 'kill').mockImplementation(() => true);

      try {
        await Promise.all([
          stopQuentOpenDbChild(child, { stopTimeoutMs: 10, killTimeoutMs: 10 }),
          stopQuentOpenDbChild(child, { stopTimeoutMs: 10, killTimeoutMs: 10 }),
        ]);

        expect(kill.mock.calls).toEqual([
          [-43211, 'SIGINT'],
          [-43211, 'SIGKILL'],
        ]);
        expect(child.stdout.destroyed).toBe(true);
        expect(child.stderr.destroyed).toBe(true);
      } finally {
        kill.mockRestore();
      }
    }
  );

  it('terminates the Windows process tree gracefully when taskkill /T closes the child', async () => {
    const child = fakeChild(43219);
    const killer = Object.assign(new EventEmitter(), { unref: vi.fn() });
    const spawnProcess = vi.fn(() => {
      queueMicrotask(() => child.emit('close', 0, null));
      return killer;
    }) as unknown as typeof spawn;

    await stopQuentOpenDbChild(child, {
      platform: 'win32',
      spawnProcess,
      stopTimeoutMs: 50,
      killTimeoutMs: 50,
    });

    expect(spawnProcess).toHaveBeenCalledTimes(1);
    expect(spawnProcess).toHaveBeenCalledWith('taskkill', ['/PID', '43219', '/T'], {
      stdio: 'ignore',
      windowsHide: true,
    });
    expect(child.kill).not.toHaveBeenCalled();
  });

  it('uses taskkill /T on Windows and escalates to /F with a bounded wait', async () => {
    const child = fakeChild(43220);
    const killer = Object.assign(new EventEmitter(), { unref: vi.fn() });
    const spawnProcess = vi.fn(() => killer) as unknown as typeof spawn;

    await stopQuentOpenDbChild(child, {
      platform: 'win32',
      spawnProcess,
      stopTimeoutMs: 10,
      killTimeoutMs: 10,
    });

    expect(spawnProcess).toHaveBeenNthCalledWith(1, 'taskkill', ['/PID', '43220', '/T'], {
      stdio: 'ignore',
      windowsHide: true,
    });
    expect(spawnProcess).toHaveBeenNthCalledWith(2, 'taskkill', ['/PID', '43220', '/T', '/F'], {
      stdio: 'ignore',
      windowsHide: true,
    });
    expect(child.kill).not.toHaveBeenCalled();
    expect(child.stdout.destroyed).toBe(true);
    expect(child.stderr.destroyed).toBe(true);
  });

  it('falls back to child.kill on Windows when taskkill fails to spawn', async () => {
    const child = fakeChild(43221);
    const killer = Object.assign(new EventEmitter(), { unref: vi.fn() });
    const spawnProcess = vi.fn(() => {
      queueMicrotask(() => {
        killer.emit('error', new Error('ENOENT'));
        child.emit('close', 0, 'SIGINT');
      });
      return killer;
    }) as unknown as typeof spawn;

    await stopQuentOpenDbChild(child, {
      platform: 'win32',
      spawnProcess,
      stopTimeoutMs: 50,
      killTimeoutMs: 50,
    });

    expect(child.kill).toHaveBeenCalledWith('SIGINT');
  });

  it('includes late stderr output emitted between exit and close in startup errors', async () => {
    const child = fakeChild(43212);
    const spawnProcess = vi.fn(() => child) as unknown as typeof spawn;

    const launched = launchQuentOpenDb('6647', options, spawnProcess);
    child.emit('exit', 1, null);
    queueMicrotask(() => {
      child.stderr.write('final trust diagnostic\n');
      child.emit('close', 1, null);
    });

    await expect(launched).rejects.toThrow('final trust diagnostic');
  });

  it.each([
    ['Error: Api { status: "401", body: "" }', 'trust_auth'],
    ['Error: benchmark API request failed (403 Forbidden): denied', 'trust_auth'],
    ['Error: Api { status: "503 Service Unavailable", body: "unauthorized" }', 'connectivity'],
    ['Error: Api { status: "404 Not Found", body: "network timeout" }', 'internal'],
    ['Error: NothingTrusted', 'trust_auth'],
    [
      'error: the following required arguments were not provided:\n  --token <TOKEN>\n',
      'trust_auth',
    ],
    ['Error: Http(reqwest::Error { kind: Request, source: TimedOut })', 'connectivity'],
    ['Error: RunNotFound { run: "distrust-network-connection" }', 'internal'],
  ])('classifies known quent-open diagnostics: %s', async (diagnostic, code) => {
    const child = fakeChild(43215);
    const spawnProcess = vi.fn(() => child) as unknown as typeof spawn;
    const launched = launchQuentOpenDb('6647', options, spawnProcess);

    child.stderr.write(`${diagnostic}\n`);
    child.emit('exit', 1, null);
    child.emit('close', 1, null);

    await expect(launched).rejects.toMatchObject({ code });
  });

  it('warns on stderr when non-interactive startup loses some viewers', async () => {
    const child = fakeChild(43213);
    const spawnProcess = vi.fn(() => child) as unknown as typeof spawn;
    const stderrWrite = vi.spyOn(process.stderr, 'write').mockImplementation(() => true);
    const kill = vi.spyOn(process, 'kill').mockImplementation((_pid, signal) => {
      queueMicrotask(() => child.emit('close', 0, signal));
      return true;
    });

    try {
      const launched = launchQuentOpenDb('6647', options, spawnProcess);
      child.stdout.write('discovered 3 context(s) -> 2 viewer(s)\n');
      child.stderr.write('viewer build failed: missing revision\n');
      child.stdout.write('ready: query-engine-a — 2 context(s)  http://127.0.0.1:49152/\n');
      child.stdout.write('serving 1 viewer(s)\n');

      const handle = await launched;
      expect(handle.viewers).toHaveLength(1);
      expect(stderrWrite).toHaveBeenCalledWith(expect.stringContaining('1 of 2 viewer(s) started'));
      expect(stderrWrite).toHaveBeenCalledWith(
        expect.stringContaining('viewer build failed: missing revision')
      );
      await handle.stop();
    } finally {
      stderrWrite.mockRestore();
      kill.mockRestore();
    }
  });

  it.skipIf(process.platform === 'win32')(
    'signals remaining active children on process exit cleanup',
    async () => {
      const child = fakeChild(43214);
      const spawnProcess = vi.fn(() => child) as unknown as typeof spawn;
      const kill = vi.spyOn(process, 'kill').mockImplementation(() => true);

      try {
        const launched = launchQuentOpenDb('6647', options, spawnProcess);
        child.stdout.write('discovered 1 context(s) -> 1 viewer(s)\n');
        child.stdout.write('ready: query-engine — 1 context(s)  http://127.0.0.1:49152/\n');
        await launched;

        stopActiveQuentOpenDbChildren();

        expect(kill).toHaveBeenCalledWith(-43214, 'SIGTERM');
      } finally {
        child.emit('close', 0, 'SIGTERM');
        kill.mockRestore();
      }
    }
  );

  it('launches unique database runs serially', async () => {
    const order: string[] = [];
    let active = 0;
    let maximumActive = 0;
    const launch = vi.fn(async (run: string): Promise<QuentOpenDbHandle> => {
      active += 1;
      maximumActive = Math.max(maximumActive, active);
      order.push(`start:${run}`);
      await Promise.resolve();
      order.push(`ready:${run}`);
      active -= 1;
      return {
        run,
        viewers: [{ label: run, apiBaseUrl: `http://${run}/api` }],
        stop: vi.fn(),
      };
    });

    const handles = await launchQuentOpenDbRuns(['6647', '6650', '6647'], options, launch);

    expect(handles.map(handle => handle.run)).toEqual(['6647', '6650']);
    expect(order).toEqual(['start:6647', 'ready:6647', 'start:6650', 'ready:6650']);
    expect(maximumActive).toBe(1);
  });

  it('stops earlier runs when a later launch fails', async () => {
    const stop = vi.fn().mockResolvedValue(undefined);
    const launch = vi
      .fn()
      .mockResolvedValueOnce({
        run: '6647',
        viewers: [{ label: '6647', apiBaseUrl: 'http://6647/api' }],
        stop,
      })
      .mockRejectedValueOnce(new Error('startup failed'));

    await expect(launchQuentOpenDbRuns(['6647', '6650'], options, launch)).rejects.toThrow(
      'startup failed'
    );
    expect(stop).toHaveBeenCalledOnce();
  });

  it('stops started runs and skips later runs when startup is aborted', async () => {
    const abortController = new AbortController();
    const stop = vi.fn().mockResolvedValue(undefined);
    const launch = vi.fn(
      async (run: string, launchOptions: QuentOpenDbOptions): Promise<QuentOpenDbHandle> => {
        if (run === '6647') {
          return {
            run,
            viewers: [{ label: run, apiBaseUrl: `http://${run}/api` }],
            stop,
          };
        }
        return await new Promise((_, reject) => {
          launchOptions.signal?.addEventListener(
            'abort',
            () => reject(launchOptions.signal?.reason),
            { once: true }
          );
        });
      }
    );
    const launched = launchQuentOpenDbRuns(
      ['6647', '6650', '6651'],
      { ...options, signal: abortController.signal },
      launch
    );
    await vi.waitFor(() => expect(launch).toHaveBeenCalledTimes(2));

    abortController.abort(new DOMException('test abort', 'AbortError'));

    await expect(launched).rejects.toMatchObject({ name: 'AbortError' });
    expect(stop).toHaveBeenCalledOnce();
    expect(launch).toHaveBeenCalledTimes(2);
  });
});
