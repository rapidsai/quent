// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { parseArgs } from 'node:util';
import type { Engine } from '@quent/utils';
import { renderCommandUsage, type AskCommand, type CliOptionDescriptor } from './askCommand.types';
import { createNonInteractiveSelector, createTerminalSelector, selectEngine } from './askSelection';
import { isNonInteractive } from './cliContext';
import { missingSelection } from './cliErrors';
import { machineResult, serializeMachineOutput } from './machineOutput';
import {
  findQuerySource,
  formatQuerySourceHeading,
  ids,
  inputDatabaseRunIds,
  optionalId,
  querySourceOptions,
  querySourceOptionDescriptors,
  selectQuerySource,
  withQuerySources,
  type QuerySource,
} from './querySources';

type NamedEntity = { id: string; instance_name: string | null };

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function sorted<T extends NamedEntity>(items: T[]): T[] {
  return items.sort(
    (left, right) =>
      (left.instance_name ?? left.id).localeCompare(right.instance_name ?? right.id) ||
      left.id.localeCompare(right.id)
  );
}

function formatList(title: string, items: NamedEntity[]): string {
  return [
    title,
    ...items.map(item =>
      item.instance_name && item.instance_name !== item.id
        ? `  ${item.instance_name} (${item.id})`
        : `  ${item.id}`
    ),
  ].join('\n');
}

function selector(json: boolean | undefined) {
  return json || isNonInteractive() ? createNonInteractiveSelector() : createTerminalSelector();
}

const enginesOptions = [
  ...querySourceOptionDescriptors,
  {
    name: 'source',
    type: 'string',
    valueName: 'ID',
    description: 'Limit results to one source.',
  },
  { name: 'json', type: 'boolean', description: 'Emit versioned JSON.' },
] satisfies readonly CliOptionDescriptor[];

export const enginesCommand: AskCommand = {
  id: 'engines',
  explanation: 'Lists engines available from local or database-backed Quent APIs.',
  usage: renderCommandUsage('engines', enginesOptions),
  options: enginesOptions,
  outputSchema: 'schemas/discovery-output.schema.json',
  promptsWhenOmitted: [],
  async run(args) {
    const { values } = parseArgs({
      args,
      allowPositionals: false,
      options: {
        ...querySourceOptions,
        json: { type: 'boolean' },
        source: { type: 'string' },
      },
    });
    await withQuerySources(values, inputDatabaseRunIds, async ({ sources, databaseMode }) => {
      const requestedSource = optionalId(values.source);
      const selectedSources = requestedSource
        ? [findQuerySource(sources, requestedSource)]
        : sources;
      const results = await Promise.allSettled(
        selectedSources.map(async source => ({
          source,
          engines: sorted((await source.api.fetchListEngines()).items),
        }))
      );
      const catalogs: Array<{ source: QuerySource; engines: Engine[] }> = [];
      const failures: Array<{ source: QuerySource; reason: unknown }> = [];
      results.forEach((result, index) => {
        if (result.status === 'fulfilled') {
          catalogs.push(result.value);
        } else {
          failures.push({ source: selectedSources[index]!, reason: result.reason });
        }
      });
      if (catalogs.length === 0 && failures.length > 0) {
        const summary = failures
          .map(
            ({ source, reason }) =>
              `source "${source.label}" (${source.id}): ${errorMessage(reason)}`
          )
          .join('; ');
        throw new Error(`Unable to list engines from ${summary}`);
      }
      for (const { source, reason } of failures) {
        process.stderr.write(
          `Warning: unable to list engines from source "${source.label}" (${source.id}): ${errorMessage(reason)}\n`
        );
      }
      const data =
        databaseMode || selectedSources.length > 1
          ? catalogs.flatMap(({ source, engines }) =>
              engines.map(engine => ({
                sourceId: source.id,
                sourceLabel: source.label,
                appBaseUrl: source.appBaseUrl,
                ...engine,
              }))
            )
          : (catalogs[0]?.engines ?? []);
      const human = catalogs
        .map(({ source, engines }) =>
          formatList(
            databaseMode || selectedSources.length > 1
              ? `Engines from ${formatQuerySourceHeading(source)}`
              : 'Engines',
            engines
          )
        )
        .join('\n\n');
      process.stdout.write(
        values.json ? serializeMachineOutput(machineResult('engines', data)) : `${human}\n`
      );
    });
  },
};

const queriesOptions = [
  ...querySourceOptionDescriptors,
  {
    name: 'engine',
    type: 'string',
    valueName: 'ID',
    description: 'Engine ID.',
    requiredInNonInteractive: true,
  },
  {
    name: 'source',
    type: 'string',
    valueName: 'ID',
    description: 'Query source when multiple sources are available.',
  },
  { name: 'json', type: 'boolean', description: 'Emit versioned JSON.' },
] satisfies readonly CliOptionDescriptor[];

export const queriesCommand: AskCommand = {
  id: 'queries',
  explanation: 'Lists queries for an engine from a local or database-backed Quent API.',
  usage: renderCommandUsage('queries', queriesOptions),
  options: queriesOptions,
  outputSchema: 'schemas/discovery-output.schema.json',
  promptsWhenOmitted: ['engine', 'source'],
  async run(args) {
    const { values } = parseArgs({
      args,
      allowPositionals: false,
      options: {
        ...querySourceOptions,
        engine: { type: 'string' },
        json: { type: 'boolean' },
        source: { type: 'string' },
      },
    });
    if ((values.json || isNonInteractive()) && !optionalId(values.engine)) {
      throw missingSelection(
        `${values.json ? 'JSON' : 'Non-interactive'} mode requires explicit --engine. Run "pixi run quent engines --json" first.`
      );
    }
    if ((values.json || isNonInteractive()) && values.db && ids(values['db-run']).length === 0) {
      throw missingSelection(
        `${values.json ? 'JSON' : 'Non-interactive'} mode requires explicit --db-run values instead of --db.`
      );
    }
    await withQuerySources(
      values,
      inputDatabaseRunIds,
      async ({ sources, databaseMode, signal }) => {
        const select = selector(values.json);
        const source = await selectQuerySource(
          sources,
          optionalId(values.source),
          select,
          undefined,
          signal
        );
        const engineId =
          values.engine ?? (await selectEngine(source.api, select, 'Select an engine', signal));
        const catalog = await source.api.fetchListQueries(engineId);
        const queries = sorted(catalog.items);
        const data = {
          ...(databaseMode ? { sourceId: source.id, sourceLabel: source.label } : {}),
          appBaseUrl: source.appBaseUrl,
          engineId,
          initial_group_by_attribute: catalog.initial_group_by_attribute,
          queries,
        };
        process.stdout.write(
          values.json
            ? serializeMachineOutput(machineResult('queries', data))
            : `${formatList(
                `Queries for ${databaseMode ? `${formatQuerySourceHeading(source)} · ` : ''}${engineId}`,
                queries
              )}\n`
        );
      }
    );
  },
};

export const discoveryCommands = [enginesCommand, queriesCommand] as const;
