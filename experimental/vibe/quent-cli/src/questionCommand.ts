// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { parseArgs } from 'node:util';
import type { QuestionCliValues, RegisteredQuestion } from './questions/question.types';
import { renderCommandUsage, type AskCommand } from './askCommand.types';
import {
  createNonInteractiveSelector,
  createNonInteractiveTreeSelector,
  createTerminalSelector,
  missingQueryTreeSelection,
  resolveAskSelections,
} from './askSelection';
import { isNonInteractive } from './cliContext';
import { missingSelection } from './cliErrors';
import { machineResult, serializeMachineOutput } from './machineOutput';
import {
  formatQuerySourceHeading,
  inputDatabaseRunIds,
  optionalId,
  querySourceOptions,
  querySourceOptionDescriptors,
  selectQuerySource,
  withQuerySources,
  type QuerySourceCliValues,
} from './querySources';

export function createQuestionCommand(question: RegisteredQuestion): AskCommand {
  const parameters = question.metadata.parameters;
  const parameterOptions = Object.fromEntries(
    parameters.map(({ name }) => [name, { type: 'string' as const }])
  );
  const options = [
    ...querySourceOptionDescriptors,
    {
      name: 'engine',
      type: 'string' as const,
      valueName: 'ID',
      description: 'Engine ID.',
      requiredInNonInteractive: true,
    },
    {
      name: 'query',
      type: 'string' as const,
      valueName: 'ID',
      description: 'Query ID.',
      requiredInNonInteractive: true,
    },
    {
      name: 'source',
      type: 'string' as const,
      valueName: 'ID',
      description: 'Query source when multiple sources are available.',
    },
    ...parameters.map(parameter => ({
      name: parameter.name,
      type: 'string' as const,
      valueName: 'VALUE',
      description: parameter.description,
      requiredInNonInteractive: parameter.required,
    })),
    {
      name: 'base',
      type: 'string' as const,
      valueName: 'URL',
      description: 'Quent UI deep-link base.',
    },
    { name: 'json', type: 'boolean' as const, description: 'Emit versioned JSON.' },
  ];
  return {
    id: question.metadata.id,
    explanation: question.metadata.explanation,
    usage: renderCommandUsage(question.metadata.id, options),
    options,
    outputSchema: 'schemas/analysis-output.schema.json',
    promptsWhenOmitted: [
      'source when multiple sources are available',
      'engine',
      'query',
      ...parameters.filter(parameter => parameter.required).map(parameter => parameter.name),
    ],
    async run(args) {
      const { values } = parseArgs({
        args,
        allowPositionals: false,
        options: {
          ...parameterOptions,
          ...querySourceOptions,
          base: { type: 'string' },
          engine: { type: 'string' },
          json: { type: 'boolean' },
          operator: { type: 'string' },
          query: { type: 'string' },
          source: { type: 'string' },
        },
      });
      const parsedValues: QuerySourceCliValues = values;
      const questionValues: QuestionCliValues = {
        base: values.base,
        engine: values.engine,
        json: values.json,
        operator: values.operator,
        query: values.query,
      };
      for (const { name } of parameters) {
        const value = parsedValues[name];
        if (typeof value === 'string') {
          questionValues[name] = value;
        }
      }
      if (isNonInteractive()) {
        if (!optionalId(values.engine)) {
          throw missingQueryTreeSelection('Select an engine');
        }
        if (!optionalId(values.query)) {
          throw missingQueryTreeSelection('Select a query');
        }
        for (const parameter of parameters) {
          if (parameter.required && !optionalId(questionValues[parameter.name])) {
            throw missingSelection(
              `Option --${parameter.name} is required in non-interactive mode.`
            );
          }
        }
      }
      await withQuerySources(
        values,
        inputDatabaseRunIds,
        async ({ sources, databaseMode, signal }) => {
          const select = isNonInteractive()
            ? createNonInteractiveSelector()
            : createTerminalSelector();
          const source = await selectQuerySource(
            sources,
            optionalId(values.source),
            select,
            'Select the query source',
            signal
          );
          const requireResource = parameters.some(
            parameter => parameter.name === 'resource' && parameter.required
          );
          const selections = await resolveAskSelections({
            values: questionValues,
            api: source.api,
            select,
            ...(isNonInteractive() ? { selectTree: createNonInteractiveTreeSelector() } : {}),
            requireResource,
          });
          const result = await question.run(
            {
              engineId: selections.engineId,
              queryId: selections.queryId,
              ...(values.base ? { appBaseUrl: values.base } : {}),
              queryBundle: selections.queryBundle,
              api: { fetchEntityList: source.api.fetchEntityList },
            },
            selections.values
          );
          const output = databaseMode
            ? { ...result, source: { id: source.id, label: source.label } }
            : result;
          process.stdout.write(
            values.json
              ? serializeMachineOutput(machineResult(question.metadata.id, output))
              : `${databaseMode ? `Source: ${formatQuerySourceHeading(source)}\n` : ''}${question.formatHuman(result)}\n`
          );
        }
      );
    },
  };
}
