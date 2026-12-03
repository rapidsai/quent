// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { Readable } from 'node:stream';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { getAskCommand } from './askCommands';
import { isNonInteractive } from './cliContext';
import { jsonSessionCommand, runJsonSession, runJsonSessionRequests } from './jsonSession';

async function* requestLines(...lines: string[]): AsyncGenerator<string> {
  yield* lines;
}

describe('JSON command session', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('injects JSON mode, reports request errors, and continues', async () => {
    const enginesRun = vi
      .spyOn(getAskCommand('engines'), 'run')
      .mockRejectedValueOnce(new Error('temporary failure'))
      .mockResolvedValueOnce();
    const write = vi.fn();

    await runJsonSessionRequests(
      requestLines(
        '{"command":"engines","args":["--source","6647"]}',
        '{"command":"engines"}',
        '{"command":"exit"}'
      ),
      write
    );

    expect(enginesRun).toHaveBeenNthCalledWith(1, ['--source', '6647', '--json']);
    expect(enginesRun).toHaveBeenNthCalledWith(2, ['--json']);
    expect(JSON.parse(write.mock.calls[0]![0])).toMatchObject({
      command: 'engines',
      error: { message: 'temporary failure' },
    });
    expect(write.mock.calls[0]![0]).not.toContain('\n ');
  });

  it('keeps malformed requests inside the machine protocol', async () => {
    const enginesRun = vi.spyOn(getAskCommand('engines'), 'run').mockResolvedValue();
    const write = vi.fn();

    await runJsonSessionRequests(
      requestLines(
        'not JSON',
        '[]',
        '{"command":""}',
        '{"command":"engines","args":[1]}',
        '{"command":"engines","args":["--non-interactive"]}',
        '{"command":"exit"}'
      ),
      write
    );

    expect(enginesRun).toHaveBeenCalledExactlyOnceWith(['--json']);
    expect(JSON.parse(write.mock.calls[0]![0])).toMatchObject({
      command: null,
      error: { code: 'usage', message: 'Session request contains malformed JSON.' },
    });
    expect(JSON.parse(write.mock.calls[1]![0])).toMatchObject({
      command: null,
      error: { code: 'usage', message: 'Session request must be a JSON object.' },
    });
    expect(JSON.parse(write.mock.calls[2]![0])).toMatchObject({
      command: null,
      error: { code: 'usage', message: 'Session request requires a non-empty string "command".' },
    });
    expect(JSON.parse(write.mock.calls[3]![0])).toMatchObject({
      command: null,
      error: { code: 'usage', message: 'Session request "args" must be an array of strings.' },
    });
  });

  it('enforces non-interactive mode, preserves exitCode, and runs until stdin closes', async () => {
    const previousExitCode = process.exitCode;
    let sawNonInteractive = false;
    const enginesRun = vi.spyOn(getAskCommand('engines'), 'run').mockImplementation(async () => {
      sawNonInteractive = isNonInteractive();
      process.exitCode = 5;
    });
    const input = Readable.from(['{"command":"engines"}\n']);

    try {
      await runJsonSession(['--json'], input);
      expect(sawNonInteractive).toBe(true);
      expect(isNonInteractive()).toBe(false);
      expect(process.exitCode).toBe(previousExitCode);
      expect(enginesRun).toHaveBeenCalledWith(['--json']);
      expect(jsonSessionCommand.promptsWhenOmitted).toEqual([]);
    } finally {
      process.exitCode = previousExitCode;
    }
  });

  it('lingers after EOF when requested but not after an explicit exit', async () => {
    const wait = vi.fn().mockResolvedValue(undefined);

    await runJsonSession(['--json', '--linger'], Readable.from([]), wait);
    expect(wait).toHaveBeenCalledWith(expect.any(AbortSignal));

    wait.mockClear();
    await runJsonSession(['--json', '--linger'], Readable.from(['{"command":"exit"}\n']), wait);
    expect(wait).not.toHaveBeenCalled();
  });

  it('requires --json and explicit database runs with typed errors', async () => {
    await expect(runJsonSession([], Readable.from([]))).rejects.toMatchObject({
      code: 'usage',
      message: 'Session mode requires --json.',
    });
    await expect(runJsonSession(['--db', '--json'], Readable.from([]))).rejects.toMatchObject({
      code: 'missing_selection',
      message: expect.stringContaining('requires explicit --db-run'),
    });
  });
});
