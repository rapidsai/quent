// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { questionRegistry } from './questions/questionRegistry';
import type { AskCommand } from './askCommand.types';
import { capabilitiesCommand } from './capabilitiesCommand';
import { CliError } from './cliErrors';
import { discoveryCommands } from './discoveryCommands';
import { doctorCommand } from './doctorCommand';
import { jsonSessionCommand } from './jsonSession';
import { createQuestionCommand } from './questionCommand';
import { queryDiffCommand } from './queryDiff';
import { rawEvidenceCommands } from './rawEvidenceCommands';
import { regressionRankCommand } from './regressionRank';

const commands = [
  ...discoveryCommands,
  regressionRankCommand,
  ...rawEvidenceCommands,
  ...[...questionRegistry.values()].map(createQuestionCommand),
  queryDiffCommand,
  capabilitiesCommand,
  doctorCommand,
  jsonSessionCommand,
];

export const askCommandRegistry: ReadonlyMap<string, AskCommand> = new Map(
  commands.map(command => [command.id, command])
);

export const askUsage = `Usage:
  pixi run quent <command> [options]

Commands:
${commands.map(command => `  ${command.id.padEnd(28)} ${command.explanation}`).join('\n')}

Run "pixi run quent <command> --help" for command options.`;

export function getAskCommand(commandId: string): AskCommand {
  const command = askCommandRegistry.get(commandId);
  if (!command) {
    throw new CliError(
      `Unknown ask command "${commandId}". Supported commands: ${[...askCommandRegistry.keys()].join(', ')}.`,
      'usage'
    );
  }
  return command;
}
