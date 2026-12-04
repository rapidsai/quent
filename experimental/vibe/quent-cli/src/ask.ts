// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { runAskCommandLoop, shouldRunCommandLoop } from './askLoop';
import { askUsage, getAskCommand } from './askCommands';
import { createTerminalSelector } from './askSelection';
import { parseGlobalArgs, setNonInteractive } from './cliContext';
import { classifyCliError } from './cliErrors';
import { machineError, serializeMachineOutput } from './machineOutput';
import { withReusableQuerySources } from './querySources';

const parsedGlobal = parseGlobalArgs(process.argv.slice(2));
setNonInteractive(parsedGlobal.nonInteractive);
const [commandId, ...args] = parsedGlobal.args;
let selectedUsage = askUsage;
try {
  if (!commandId || commandId === '--help' || commandId === '-h') {
    process.stdout.write(`${askUsage}\n`);
  } else {
    const command = getAskCommand(commandId);
    selectedUsage = command.usage;
    if (args.length === 1 && (args[0] === '--help' || args[0] === '-h')) {
      process.stdout.write(`${command.usage}\n`);
    } else if (command.availableInLoop !== false && shouldRunCommandLoop(args)) {
      await withReusableQuerySources(() =>
        runAskCommandLoop(commandId, args, createTerminalSelector(), selectedCommand => {
          selectedUsage = selectedCommand.usage;
        })
      );
    } else {
      await command.run(args);
    }
  }
} catch (error) {
  const failure = classifyCliError(error);
  if (args.includes('--json')) {
    process.stderr.write(serializeMachineOutput(machineError(commandId ?? null, error)));
  } else {
    const showUsage = selectedUsage === askUsage || failure.code === 'usage';
    process.stderr.write(`${failure.message}${showUsage ? `\n\n${selectedUsage}` : ''}\n`);
  }
  process.exitCode = failure.exitCode;
}
