// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import path from 'node:path';
import { classifyHttpStatus, CliError, type CliErrorCode } from './cliErrors';

const REPOSITORY_ROOT = path.resolve(import.meta.dirname, '../../../..');
const MAX_CAPTURED_OUTPUT = 64 * 1024;
const STOP_TIMEOUT_MS = 5_000;
const FORCE_STOP_TIMEOUT_MS = 1_000;
const STDIO_DRAIN_TIMEOUT_MS = 250;
const closedChildren = new WeakSet<ChildProcess>();
const stoppingChildren = new WeakMap<ChildProcess, Promise<void>>();
const activeChildren = new Set<ChildProcess>();
let exitCleanupRegistered = false;

export function stopActiveQuentOpenDbChildren(): void {
  for (const child of activeChildren) {
    signalChildTree(child, 'SIGTERM', { sync: true });
  }
  activeChildren.clear();
}

function trackActiveChild(child: ChildProcess): void {
  activeChildren.add(child);
  if (!exitCleanupRegistered) {
    exitCleanupRegistered = true;
    process.on('exit', stopActiveQuentOpenDbChildren);
  }
}

export interface QuentOpenDbOptions {
  apiBaseUrl?: string;
  interactive: boolean;
  signal?: AbortSignal;
  token?: string;
  trust: readonly string[];
  trustAll: boolean;
}

export interface QuentOpenDbHandle {
  run: string;
  viewers: QuentOpenDbViewer[];
  stop(): Promise<void>;
}

export interface QuentOpenDbViewer {
  label: string;
  apiBaseUrl: string;
}

export interface QuentOpenReadyState {
  viewerCount?: number;
  viewer?: QuentOpenDbViewer;
}

export function parseQuentOpenLine(line: string): QuentOpenReadyState {
  const discoveredMatch = line.match(/discovered \d+ context\(s\) -> (\d+) viewer\(s\)/u);
  const servingMatch = line.match(/\bserving (\d+) viewer\(s\)/u);
  const readyMatch = line.match(/\bready:\s*(.+?)\s+(https?:\/\/\S+)\s*$/u);
  return {
    ...(servingMatch || discoveredMatch
      ? { viewerCount: Number((servingMatch ?? discoveredMatch)![1]) }
      : {}),
    ...(readyMatch
      ? {
          viewer: {
            label: readyMatch[1]!.trim(),
            apiBaseUrl: `${readyMatch[2]!.replace(/\/+$/u, '')}/api`,
          },
        }
      : {}),
  };
}

export function createQuentOpenReadyTracker(): {
  consume(line: string): QuentOpenDbViewer[] | undefined;
} {
  let expectedViewerCount: number | undefined;
  const viewers: QuentOpenDbViewer[] = [];
  return {
    consume(line) {
      const state = parseQuentOpenLine(line);
      expectedViewerCount = state.viewerCount ?? expectedViewerCount;
      if (state.viewer) {
        viewers.push(state.viewer);
      }
      if (
        expectedViewerCount !== undefined &&
        expectedViewerCount > 0 &&
        viewers.length === expectedViewerCount
      ) {
        return [...viewers].sort(
          (left, right) =>
            left.label.localeCompare(right.label) || left.apiBaseUrl.localeCompare(right.apiBaseUrl)
        );
      }
      return undefined;
    },
  };
}

export function quentOpenDbArguments(run: string, options: QuentOpenDbOptions): string[] {
  return [
    'run',
    'cargo',
    'run',
    '-p',
    'quent-open',
    '--features',
    'db',
    '--',
    '--no-browser',
    ...options.trust.flatMap(remote => ['--trust', remote]),
    ...(options.trustAll ? ['--trust-all'] : []),
    'db',
    run,
  ];
}

function childEnvironment(options: QuentOpenDbOptions): NodeJS.ProcessEnv {
  return {
    ...process.env,
    ...(options.apiBaseUrl ? { QUENT_OPEN_API_BASE_URL: options.apiBaseUrl } : {}),
    ...(options.token ? { QUENT_OPEN_TOKEN: options.token } : {}),
  };
}

function outputTail(output: string): string {
  return output.split('\n').slice(-20).join('\n').trim();
}

function captureOutput(output: string, chunk: string): string {
  return `${output}${chunk}`.slice(-MAX_CAPTURED_OUTPUT);
}

// quent-open reports startup failures as text on stderr, with no machine error code.
function classifyStartupFailure(stderr: string): CliErrorCode {
  const status =
    /^Error: Api \{ status: "(\d{3})(?= |")/mu.exec(stderr)?.[1] ??
    /^Error: benchmark API request failed \((\d{3})(?= |\))/mu.exec(stderr)?.[1];
  if (status) {
    return classifyHttpStatus(Number(status));
  }
  if (
    /^Error: (?:NothingTrusted\s*$|no trusted sources to build;)/mu.test(stderr) ||
    /^error: the following required arguments were not provided:\r?\n(?:[ \t]+--[^\r\n]+\r?\n)*[ \t]+--token <TOKEN>\s*$/mu.test(
      stderr
    )
  ) {
    return 'trust_auth';
  }
  if (
    /^Error: Http\(reqwest::Error \{[^\r\n]*\bsource: (?:TimedOut\b|ConnectError\()/mu.test(stderr)
  ) {
    return 'connectivity';
  }
  return 'internal';
}

function abortError(signal: AbortSignal): Error {
  return signal.reason instanceof Error
    ? signal.reason
    : new DOMException('The operation was aborted.', 'AbortError');
}

function waitForClose(child: ChildProcess, timeoutMs: number): Promise<boolean> {
  if (closedChildren.has(child)) {
    return Promise.resolve(false);
  }
  return new Promise<boolean>(resolve => {
    const onClose = () => {
      clearTimeout(timer);
      resolve(false);
    };
    const timer = setTimeout(() => {
      child.removeListener('close', onClose);
      resolve(true);
    }, timeoutMs);
    timer.unref();
    child.once('close', onClose);
  });
}

export interface StopQuentOpenDbChildOptions {
  stopTimeoutMs?: number;
  killTimeoutMs?: number;
  platform?: NodeJS.Platform;
  spawnProcess?: typeof spawn;
}

export async function stopQuentOpenDbChild(
  child: ChildProcess,
  options: StopQuentOpenDbChildOptions = {}
): Promise<void> {
  if (closedChildren.has(child)) {
    return;
  }
  const existing = stoppingChildren.get(child);
  if (existing) {
    return existing;
  }
  const stopPromise = (async () => {
    const waitingForClose = waitForClose(child, options.stopTimeoutMs ?? STOP_TIMEOUT_MS);
    signalChildTree(child, 'SIGINT', options);
    const shouldKill = await waitingForClose;
    if (shouldKill && !closedChildren.has(child)) {
      const waitingForKill = waitForClose(child, options.killTimeoutMs ?? FORCE_STOP_TIMEOUT_MS);
      signalChildTree(child, 'SIGKILL', options);
      const killTimedOut = await waitingForKill;
      if (killTimedOut && !closedChildren.has(child)) {
        child.stdout?.destroy();
        child.stderr?.destroy();
        closedChildren.add(child);
      }
    }
    activeChildren.delete(child);
  })().finally(() => {
    stoppingChildren.delete(child);
  });
  stoppingChildren.set(child, stopPromise);
  return stopPromise;
}

function killDirectChild(child: ChildProcess, signal: NodeJS.Signals): void {
  try {
    child.kill(signal);
  } catch {
    // Ignore errors when the process has already exited.
  }
}

function signalChildTree(
  child: ChildProcess,
  signal: NodeJS.Signals,
  options: { platform?: NodeJS.Platform; spawnProcess?: typeof spawn; sync?: boolean } = {}
): void {
  const platform = options.platform ?? process.platform;
  if (child.pid) {
    if (platform === 'win32') {
      const args = [
        '/PID',
        String(child.pid),
        '/T',
        ...(signal === 'SIGKILL' || options.sync ? ['/F'] : []),
      ];
      if (options.sync) {
        const result = spawnSync('taskkill', args, { stdio: 'ignore', windowsHide: true });
        if (result.error) {
          killDirectChild(child, signal);
        }
        return;
      }
      try {
        const killer = (options.spawnProcess ?? spawn)('taskkill', args, {
          stdio: 'ignore',
          windowsHide: true,
        });
        killer.once('error', () => killDirectChild(child, signal));
        killer.unref?.();
        return;
      } catch {
        killDirectChild(child, signal);
        return;
      }
    }
    try {
      process.kill(-child.pid, signal);
      return;
    } catch {
      // The process group may already be gone; fall back to the direct child.
    }
  }
  killDirectChild(child, signal);
}

function isViewerFailureLine(line: string): boolean {
  return /^viewer (?:build|startup) (?:failed|task error):/u.test(line.trim());
}

export async function launchQuentOpenDb(
  run: string,
  options: QuentOpenDbOptions,
  spawnProcess: typeof spawn = spawn
): Promise<QuentOpenDbHandle> {
  options.signal?.throwIfAborted();
  const child = spawnProcess('pixi', quentOpenDbArguments(run, options), {
    cwd: REPOSITORY_ROOT,
    detached: process.platform !== 'win32',
    env: childEnvironment(options),
    stdio: [options.interactive ? 'inherit' : 'ignore', 'pipe', 'pipe'],
  });
  trackActiveChild(child);
  child.once('close', () => {
    closedChildren.add(child);
    activeChildren.delete(child);
  });
  child.once('error', () => {
    closedChildren.add(child);
    activeChildren.delete(child);
  });
  let output = '';
  let startupStderr = '';
  let lineBuffer = '';
  let stderrLineBuffer = '';
  let isReady = false;
  let discoveredViewerCount: number | undefined;
  const viewerFailureLines: string[] = [];
  const readyTracker = createQuentOpenReadyTracker();
  const recordFailureLines = (chunk: string) => {
    stderrLineBuffer += chunk;
    const lines = stderrLineBuffer.split('\n');
    stderrLineBuffer = lines.pop() ?? '';
    for (const line of lines) {
      if (isViewerFailureLine(line)) {
        viewerFailureLines.push(line.trim());
      }
    }
  };
  child.stderr?.on('data', chunk => {
    const text = String(chunk);
    if (!isReady) {
      output = captureOutput(output, text);
      startupStderr = captureOutput(startupStderr, text);
      recordFailureLines(text);
    }
    if (options.interactive) {
      process.stderr.write(text);
    }
  });

  let onAbort: (() => void) | undefined;
  const ready = new Promise<QuentOpenDbViewer[]>((resolve, reject) => {
    if (options.signal) {
      onAbort = () => {
        reject(abortError(options.signal!));
      };
      options.signal.addEventListener('abort', onAbort, { once: true });
      if (options.signal.aborted) {
        onAbort();
      }
    }
    child.once('error', reject);
    child.once('exit', (code, signal) => {
      activeChildren.delete(child);
      if (isReady) {
        return;
      }
      void waitForClose(child, STDIO_DRAIN_TIMEOUT_MS).finally(() => {
        const tail = outputTail(output);
        reject(
          new CliError(
            `quent-open for database run "${run}" exited before becoming ready (${signal ?? code ?? 'unknown'}).${tail ? `\n${tail}` : ''}`,
            classifyStartupFailure(startupStderr)
          )
        );
      });
    });
    child.stdout?.on('data', chunk => {
      const text = String(chunk);
      if (options.interactive) {
        process.stderr.write(text);
      }
      if (isReady) {
        return;
      }
      output = captureOutput(output, text);
      lineBuffer += text;
      const lines = lineBuffer.split('\n');
      lineBuffer = lines.pop() ?? '';
      for (const line of lines) {
        const discoveredMatch = line.match(/discovered \d+ context\(s\) -> (\d+) viewer\(s\)/u);
        if (discoveredMatch) {
          discoveredViewerCount = Number(discoveredMatch[1]);
        }
        const viewers = readyTracker.consume(line);
        if (viewers) {
          isReady = true;
          resolve(viewers);
          return;
        }
      }
    });
  });

  try {
    const viewers = await ready;
    options.signal?.throwIfAborted();
    if (isViewerFailureLine(stderrLineBuffer)) {
      viewerFailureLines.push(stderrLineBuffer.trim());
    }
    if (
      !options.interactive &&
      (viewerFailureLines.length > 0 ||
        (discoveredViewerCount !== undefined && viewers.length < discoveredViewerCount))
    ) {
      const countSummary =
        discoveredViewerCount !== undefined && viewers.length < discoveredViewerCount
          ? ` (${viewers.length} of ${discoveredViewerCount} viewer(s) started)`
          : '';
      const details = viewerFailureLines.length > 0 ? `\n${viewerFailureLines.join('\n')}` : '';
      process.stderr.write(
        `Warning: quent-open reported viewer failures for database run "${run}"${countSummary}.${details}\n`
      );
    }
    return {
      run,
      viewers,
      stop: () => stopQuentOpenDbChild(child),
    };
  } catch (error) {
    await stopQuentOpenDbChild(child);
    throw error;
  } finally {
    if (options.signal && onAbort) {
      options.signal.removeEventListener('abort', onAbort);
    }
  }
}

export async function launchQuentOpenDbRuns(
  runs: readonly string[],
  options: QuentOpenDbOptions,
  launch: typeof launchQuentOpenDb = launchQuentOpenDb
): Promise<QuentOpenDbHandle[]> {
  const handles: QuentOpenDbHandle[] = [];
  try {
    for (const run of [...new Set(runs)]) {
      options.signal?.throwIfAborted();
      handles.push(await launch(run, options));
    }
    return handles;
  } catch (error) {
    await stopQuentOpenDbRuns(handles);
    throw error;
  }
}

export async function stopQuentOpenDbRuns(handles: readonly QuentOpenDbHandle[]): Promise<void> {
  await Promise.allSettled([...handles].reverse().map(handle => handle.stop()));
}
