// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { AskCommand } from './askCommand.types';
import { askCommandRegistry, getAskCommand } from './askCommands';
import type { SelectFromList } from './askSelection';
import { isNonInteractive } from './cliContext';

const EXIT_COMMAND = '__exit';
const CI_VARIABLES = ['CI', 'GITHUB_ACTIONS', 'TRAVIS', 'JENKINS_URL', 'CIRCLECI'];

export function shouldRunCommandLoop(
  args: readonly string[],
  inputIsTTY = process.stdin.isTTY,
  outputIsTTY = process.stdout.isTTY,
  errorIsTTY = process.stderr.isTTY
): boolean {
  const usesDatabase = args.some(
    arg => arg === '--db' || arg === '--db-run' || arg.startsWith('--db-run=')
  );
  const inCi = CI_VARIABLES.some(name => {
    const value = process.env[name]?.trim().toLowerCase();
    return value && value !== 'false' && value !== '0';
  });
  return Boolean(
    !isNonInteractive() &&
    !inCi &&
    inputIsTTY &&
    outputIsTTY &&
    errorIsTTY &&
    usesDatabase &&
    !args.includes('--json')
  );
}

export async function runAskCommandLoop(
  initialCommandId: string,
  initialArgs: string[],
  select: SelectFromList,
  onCommand: (command: AskCommand) => void = () => undefined
): Promise<void> {
  let commandId = initialCommandId;
  let args = initialArgs;
  while (true) {
    const command = getAskCommand(commandId);
    onCommand(command);
    await command.run(args);

    commandId = await select('Run another command', [
      ...[...askCommandRegistry.values()]
        .filter(candidate => candidate.availableInLoop !== false)
        .map(candidate => ({
          value: candidate.id,
          label: `${candidate.id} — ${candidate.explanation}`,
        })),
      { value: EXIT_COMMAND, label: 'Exit' },
    ]);
    if (commandId === EXIT_COMMAND) {
      return;
    }
    args = [];
  }
}
