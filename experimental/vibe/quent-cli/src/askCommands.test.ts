// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { describe, expect, it } from 'vitest';
import { askCommandRegistry, askUsage, getAskCommand } from './askCommands';

describe('ask command dispatcher', () => {
  it('registers analysis questions and specialized commands', () => {
    expect([...askCommandRegistry.keys()]).toEqual([
      'engines',
      'queries',
      'regression-rank',
      'resources',
      'entities',
      'single-timeline',
      'bulk-timelines',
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
    expect(askUsage).not.toContain('query-groups');
    expect(askUsage).toContain('query-lifecycle');
    expect(askUsage).toContain('regression-rank');
    expect(askUsage).toContain('bulk-timelines');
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
  });

  it('supports database-backed sources in every command', () => {
    for (const command of [...askCommandRegistry.values()].filter(command =>
      [
        'engines',
        'queries',
        'regression-rank',
        'resources',
        'entities',
        'single-timeline',
        'bulk-timelines',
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

  it('describes selections that may prompt independently of JSON output', () => {
    for (const command of ['operator-facts', 'query-diff']) {
      const descriptor = getAskCommand(command);
      expect(descriptor.options?.map(option => option.name)).toContain('json');
      expect(descriptor.promptsWhenOmitted?.length).toBeGreaterThan(0);
    }
  });

  it('only advertises options used by current questions', () => {
    const usage = getAskCommand('operator-facts').usage;

    expect(usage).toContain('--operator');
    for (const option of ['--resource', '--entity-type', '--start', '--end', '--limit']) {
      expect(usage).not.toContain(option);
    }
  });

  it('rejects unknown commands with the supported command list', () => {
    expect(() => getAskCommand('unknown')).toThrow(
      'Supported commands: engines, queries, regression-rank, resources, entities, single-timeline, bulk-timelines, query-lifecycle, query-structure, operator-facts, operator-statistics-summary, query-diff, capabilities, doctor, session'
    );
  });
});
