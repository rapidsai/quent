// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { parseArgs } from 'node:util';
import {
  rankQueryRegressions,
  type RegressionAlignment,
  type RegressionRankClass,
} from '@quent/query-analysis';
import { renderCommandUsage, type AskCommand, type CliOptionDescriptor } from './askCommand.types';
import { missingSelection } from './cliErrors';
import { machineResult, serializeMachineOutput } from './machineOutput';
import {
  findQuerySource,
  ids,
  inputDatabaseRunIds,
  optionalId,
  querySourceOptionDescriptors,
  querySourceOptions,
  withQuerySources,
} from './querySources';

type RankValue = string | string[] | boolean | undefined;

const options = [
  ...querySourceOptionDescriptors,
  {
    name: 'baseline-source',
    type: 'string',
    valueName: 'ID',
    description: 'Baseline query source.',
    requiredInNonInteractive: true,
  },
  {
    name: 'candidate-source',
    type: 'string',
    valueName: 'ID',
    description: 'Candidate query source.',
    requiredInNonInteractive: true,
  },
  {
    name: 'baseline-engine',
    type: 'string',
    valueName: 'ID',
    description: 'Baseline engine ID.',
    requiredInNonInteractive: true,
  },
  {
    name: 'candidate-engine',
    type: 'string',
    valueName: 'ID',
    description: 'Candidate engine ID.',
    requiredInNonInteractive: true,
  },
  {
    name: 'alignment',
    type: 'string',
    valueName: 'MODE',
    description: 'Alignment mode: attribute or sequence.',
    requiredInNonInteractive: true,
  },
  {
    name: 'align-key',
    type: 'string',
    valueName: 'KEY',
    multiple: true,
    description: 'Custom attribute key for attribute alignment.',
  },
  {
    name: 'executions-per-query',
    type: 'string',
    valueName: 'N',
    description: 'Execution count per logical query for sequence alignment.',
  },
  {
    name: 'warmup-count',
    type: 'string',
    valueName: 'N',
    description: 'Leading executions classified as warmup (default: 0).',
  },
  {
    name: 'class',
    type: 'string',
    valueName: 'CLASS',
    description: 'Rank all, warmup, or hot executions (default: all).',
  },
  {
    name: 'top',
    type: 'string',
    valueName: 'N',
    description: 'Limit ranked groups in the rendered output.',
  },
  { name: 'json', type: 'boolean', description: 'Emit versioned JSON.' },
] satisfies readonly CliOptionDescriptor[];

function integer(value: RankValue, name: string, defaultValue?: number): number {
  const text = optionalId(value);
  if (text === undefined && defaultValue !== undefined) return defaultValue;
  const parsed = Number(text);
  if (!Number.isInteger(parsed) || parsed < 0) {
    throw new Error(`--${name} must be a non-negative integer.`);
  }
  return parsed;
}

function required(value: RankValue, name: string): string {
  const result = optionalId(value);
  if (!result) {
    throw missingSelection(`Regression ranking requires --${name}.`);
  }
  return result;
}

function renderHuman(data: {
  result: ReturnType<typeof rankQueryRegressions>;
  top: number | null;
}): string {
  const groups = data.top === null ? data.result.groups : data.result.groups.slice(0, data.top);
  return [
    `Regression rank (${data.result.rankClass})`,
    `Baseline: ${data.result.all.baselineSeconds.toFixed(6)} s`,
    `Candidate: ${data.result.all.candidateSeconds.toFixed(6)} s`,
    `Delta: ${data.result.all.deltaSeconds.toFixed(6)} s`,
    '',
    'Rank  Group  Baseline (s)  Candidate (s)  Delta (s)  Share',
    ...groups.map(
      (group, index) =>
        `${String(index + 1).padEnd(5)} ${group.alignmentKey.padEnd(18)} ${group.baselineSeconds
          .toFixed(6)
          .padStart(12)} ${group.candidateSeconds.toFixed(6).padStart(14)} ${group.deltaSeconds
          .toFixed(6)
          .padStart(10)} ${((group.shareOfPositiveRegression ?? 0) * 100).toFixed(1)}%`
    ),
    '',
    `Unmatched baseline / candidate: ${data.result.unmatchedBaseline.length} / ${data.result.unmatchedCandidate.length}`,
    `Ambiguous baseline / candidate: ${data.result.ambiguousBaseline.length} / ${data.result.ambiguousCandidate.length}`,
  ].join('\n');
}

export const regressionRankCommand: AskCommand = {
  id: 'regression-rank',
  explanation: 'Aligns and ranks query regressions across two complete captures.',
  usage: renderCommandUsage('regression-rank', options),
  options,
  outputSchema: 'schemas/regression-rank-output.schema.json',
  promptsWhenOmitted: [
    'baseline-source',
    'candidate-source',
    'baseline-engine',
    'candidate-engine',
    'alignment',
  ],
  async run(args) {
    const { values } = parseArgs({
      args,
      allowPositionals: false,
      options: {
        ...querySourceOptions,
        'baseline-source': { type: 'string' },
        'candidate-source': { type: 'string' },
        'baseline-engine': { type: 'string' },
        'candidate-engine': { type: 'string' },
        alignment: { type: 'string' },
        'align-key': { type: 'string', multiple: true },
        'executions-per-query': { type: 'string' },
        'warmup-count': { type: 'string' },
        class: { type: 'string' },
        top: { type: 'string' },
        json: { type: 'boolean' },
      },
    });
    await withQuerySources(values, inputDatabaseRunIds, async ({ sources, databaseMode }) => {
      const baselineSource = findQuerySource(
        sources,
        required(values['baseline-source'], 'baseline-source')
      );
      const candidateSource = findQuerySource(
        sources,
        required(values['candidate-source'], 'candidate-source')
      );
      const baselineEngine = required(values['baseline-engine'], 'baseline-engine');
      const candidateEngine = required(values['candidate-engine'], 'candidate-engine');
      const [baselineCatalog, candidateCatalog] = await Promise.all([
        baselineSource.api.fetchListQueries(baselineEngine),
        candidateSource.api.fetchListQueries(candidateEngine),
      ]);
      const mode = required(values.alignment, 'alignment');
      const warmupCount = integer(values['warmup-count'], 'warmup-count', 0);
      let alignment: RegressionAlignment;
      if (mode === 'sequence') {
        const executionsPerQuery = integer(values['executions-per-query'], 'executions-per-query');
        alignment = { mode, executionsPerQuery, warmupCount };
      } else if (mode === 'attribute') {
        const explicitKeys = ids(values['align-key']);
        const commonHint =
          baselineCatalog.initial_group_by_attribute &&
          baselineCatalog.initial_group_by_attribute === candidateCatalog.initial_group_by_attribute
            ? baselineCatalog.initial_group_by_attribute
            : null;
        const keys = explicitKeys.length > 0 ? explicitKeys : commonHint ? [commonHint] : [];
        if (keys.length === 0) {
          throw missingSelection(
            'Attribute alignment requires --align-key because the catalogs have no common grouping hint.'
          );
        }
        alignment = { mode, keys, warmupCount };
      } else {
        throw new Error('--alignment must be "attribute" or "sequence".');
      }
      const rankClass = optionalId(values.class) ?? 'all';
      if (!['all', 'warmup', 'hot'].includes(rankClass)) {
        throw new Error('--class must be "all", "warmup", or "hot".');
      }
      const topText = optionalId(values.top);
      const top = topText === undefined ? null : integer(topText, 'top');
      const result = rankQueryRegressions(
        baselineCatalog.items,
        candidateCatalog.items,
        alignment,
        rankClass as RegressionRankClass
      );
      const data = {
        evidence: {
          class: 'derived',
          explanation:
            'Recorded catalog ordering, attributes, and completed offsets are observed; alignment, aggregation, deltas, and ranking are deterministic.',
        },
        sources: {
          baseline: {
            id: baselineSource.id,
            label: baselineSource.label,
            appBaseUrl: baselineSource.appBaseUrl,
            engineId: baselineEngine,
          },
          candidate: {
            id: candidateSource.id,
            label: candidateSource.label,
            appBaseUrl: candidateSource.appBaseUrl,
            engineId: candidateEngine,
          },
        },
        catalogHints: {
          baseline: baselineCatalog.initial_group_by_attribute,
          candidate: candidateCatalog.initial_group_by_attribute,
        },
        result,
        limitations: [
          ...result.limitations,
          ...(databaseMode
            ? ['Database-backed viewer links remain valid only while their CLI session is running.']
            : []),
        ],
      };
      process.stdout.write(
        values.json
          ? serializeMachineOutput(machineResult('regression-rank', data))
          : `${renderHuman({ result, top })}\n`
      );
    });
  },
};
