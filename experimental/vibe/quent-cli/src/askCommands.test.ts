// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { describe, expect, it, vi } from 'vitest';
import { askCommandRegistry, askUsage, getAskCommand } from './askCommands';
import { setNonInteractive } from './cliContext';
import { createQuestionCommand } from './questionCommand';
import { operatorFactsMetadata } from './questions/operatorFacts';

describe('ask command dispatcher', () => {
  it('registers analysis questions and specialized commands', () => {
    expect([...askCommandRegistry.keys()]).toEqual([
      'engines',
      'queries',
      'query-lifecycle',
      'query-structure',
      'operator-facts',
      'operator-statistics-summary',
      'query-diff',
      'capabilities',
      'doctor',
      'session',
    ]);
    expect(askUsage).toContain('pixi run quent <command>');
    expect(askUsage).toContain('--non-interactive');
    expect(askUsage).not.toContain('query-groups');
    expect(askUsage).toContain('query-lifecycle');
    expect(askUsage).toContain('query-structure');
    expect(askUsage).toContain('operator-facts');
    expect(askUsage).toContain('operator-statistics-summary');
    expect(askUsage).toContain('query-diff');
    expect(askUsage).toContain('capabilities');
    expect(askUsage).toContain('doctor');
    expect(askUsage).toContain('session');
  });

  it('provides command-specific usage', () => {
    expect(getAskCommand('query-lifecycle').usage).toContain('pixi run quent query-lifecycle');
    expect(getAskCommand('query-structure').usage).toContain('pixi run quent query-structure');
    expect(getAskCommand('operator-facts').usage).toContain('pixi run quent operator-facts');
    expect(getAskCommand('operator-statistics-summary').usage).toContain(
      'pixi run quent operator-statistics-summary'
    );
    expect(getAskCommand('query-diff').usage).toContain('pixi run quent query-diff');
    expect(getAskCommand('query-diff').usage).toContain('--[no-]combined-table');
    expect(getAskCommand('query-diff').usage).toContain(
      '--candidate entries first, then --candidate-query'
    );
    expect(getAskCommand('query-diff').usage).toContain(
      'one for all --candidate-query entries or one per entry'
    );
    for (const command of askCommandRegistry.values()) {
      expect(command.usage, command.id).toContain('--non-interactive');
    }
  });

  it('marks required options in non-interactive help', () => {
    const usage = getAskCommand('queries').usage;
    expect(usage).toMatch(/^  --engine ID +Engine ID\.? \(required with --non-interactive\)$/mu);
    expect(usage).not.toMatch(/^  --source .*required with --non-interactive/mu);
    expect(getAskCommand('query-diff').usage).toMatch(
      /^  --metric NAME +Metric to compare or all\. \(required with --non-interactive\)$/mu
    );
  });

  it('supports database-backed sources in every command', () => {
    for (const command of [...askCommandRegistry.values()].filter(command =>
      [
        'engines',
        'queries',
        'query-lifecycle',
        'query-structure',
        'operator-facts',
        'operator-statistics-summary',
        'query-diff',
        'session',
      ].includes(command.id)
    )) {
      const options = command.options?.map(option => option.name);
      expect(options).toEqual(
        expect.arrayContaining(['db-run', 'db-api-base-url', 'api-base', 'db-token'])
      );
    }
    for (const id of [
      'engines',
      'queries',
      'query-lifecycle',
      'query-structure',
      'operator-facts',
      'operator-statistics-summary',
    ]) {
      expect(getAskCommand(id).usage).toContain('--source');
    }
  });

  it('describes omission behavior on the corresponding flags', () => {
    const options = new Map(
      getAskCommand('operator-facts').options?.map(option => [option.name, option.whenOmitted])
    );
    expect(options.get('engine')).toBe('required-in-non-interactive');
    expect(options.get('query')).toBe('required-in-non-interactive');
    expect(options.get('source')).toBe('may-prompt');
    expect(options.has('json')).toBe(true);
    expect(options.get('json')).toBeUndefined();
  });

  it('only advertises options used by current questions', () => {
    const usage = getAskCommand('operator-facts').usage;

    expect(usage).toContain('--operator');
    for (const option of ['--resource', '--entity-type', '--start', '--end', '--limit']) {
      expect(usage).not.toContain(option);
    }
  });

  it('passes metadata-defined flags to questions without prompting', async () => {
    const fetch = vi.fn().mockResolvedValue(Response.json({ query_id: 'q1' }));
    const run = vi.fn().mockResolvedValue({});
    const write = vi.spyOn(process.stdout, 'write').mockImplementation(() => true);
    const command = createQuestionCommand({
      metadata: {
        ...operatorFactsMetadata,
        parameters: [
          ...operatorFactsMetadata.parameters,
          { name: 'resource', required: true, description: 'Resource ID.' },
        ],
      },
      run,
      formatHuman: vi.fn(),
    });
    vi.stubGlobal('fetch', fetch);
    setNonInteractive(true);

    try {
      await command.run([
        '--api-base',
        'http://local.test/api',
        '--engine',
        'e1',
        '--query',
        'q1',
        '--resource',
        'r1',
        '--operator',
        'o1',
        '--json',
      ]);

      expect(fetch).toHaveBeenCalledExactlyOnceWith(
        'http://local.test/api/engines/e1/query/q1',
        expect.objectContaining({ signal: expect.any(AbortSignal) })
      );
      expect(run).toHaveBeenCalledExactlyOnceWith(
        expect.objectContaining({ engineId: 'e1', queryId: 'q1' }),
        expect.objectContaining({ operator: 'o1', resource: 'r1' })
      );
    } finally {
      setNonInteractive(false);
      vi.unstubAllGlobals();
      write.mockRestore();
    }
  });

  it('fails fast on missing required flags in non-interactive mode without contacting sources', async () => {
    const fetch = vi.fn();
    const command = createQuestionCommand({
      metadata: {
        ...operatorFactsMetadata,
        parameters: [
          ...operatorFactsMetadata.parameters,
          { name: 'resource', required: true, description: 'Resource ID.' },
        ],
      },
      run: vi.fn(),
      formatHuman: vi.fn(),
    });
    vi.stubGlobal('fetch', fetch);
    setNonInteractive(true);

    try {
      for (const args of [
        ['--api-base', 'http://local.test/api', '--query', 'q1', '--resource', 'r1', '--json'],
        ['--api-base', 'http://local.test/api', '--engine', 'e1', '--resource', 'r1', '--json'],
        ['--api-base', 'http://local.test/api', '--engine', 'e1', '--query', 'q1', '--json'],
      ]) {
        await expect(command.run(args)).rejects.toMatchObject({ code: 'missing_selection' });
      }
      expect(fetch).not.toHaveBeenCalled();
    } finally {
      setNonInteractive(false);
      vi.unstubAllGlobals();
    }
  });

  it('rejects unknown commands with the supported command list', () => {
    expect(() => getAskCommand('unknown')).toThrow(
      'Supported commands: engines, queries, query-lifecycle, query-structure, operator-facts, operator-statistics-summary, query-diff, capabilities, doctor, session'
    );
  });
});
