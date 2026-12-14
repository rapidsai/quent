// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { createInterface } from 'node:readline';
import type { Readable } from 'node:stream';
import { parseArgs } from 'node:util';
import { renderCommandUsage, type AskCommand, type CliOptionDescriptor } from './askCommand.types';
import { getAskCommand } from './askCommands';
import { isNonInteractive, parseGlobalArgs, setNonInteractive } from './cliContext';
import { CliError, missingSelection } from './cliErrors';
import { machineError, serializeMachineOutput, withCompactMachineOutput } from './machineOutput';
import {
  ids,
  inputDatabaseRunIds,
  querySourceOptions,
  querySourceOptionDescriptors,
  withQuerySources,
  withReusableQuerySources,
} from './querySources';

const sessionOptions = [
  ...querySourceOptionDescriptors,
  { name: 'json', type: 'boolean', description: 'Read JSON Lines requests from stdin.' },
] satisfies readonly CliOptionDescriptor[];

export const jsonSessionUsage = renderCommandUsage(
  'session',
  sessionOptions,
  '[options] --json',
  `Request:
  {"command":"queries","args":["--source","SOURCE_ID","--engine","ENGINE_ID"]}

Use the sourceId returned by the engines command.
Send {"command":"exit"} or close stdin to stop the session.`
);

interface JsonSessionRequest {
  command: string;
  args: string[];
}

function parseRequest(line: string): JsonSessionRequest {
  let value: unknown;
  try {
    value = JSON.parse(line);
  } catch {
    throw new CliError('Session request contains malformed JSON.', 'usage');
  }
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    throw new CliError('Session request must be a JSON object.', 'usage');
  }
  const command = Reflect.get(value, 'command');
  const args = Reflect.get(value, 'args') ?? [];
  if (typeof command !== 'string' || command.trim() === '') {
    throw new CliError('Session request requires a non-empty string "command".', 'usage');
  }
  if (!Array.isArray(args) || args.some(arg => typeof arg !== 'string')) {
    throw new CliError('Session request "args" must be an array of strings.', 'usage');
  }
  return { command, args };
}

export async function runJsonSessionRequests(
  lines: AsyncIterable<string>,
  write: (output: string) => void = output => process.stdout.write(output)
): Promise<void> {
  await withCompactMachineOutput(async () => {
    for await (const line of lines) {
      if (!line.trim()) {
        continue;
      }
      let commandId: string | null = null;
      try {
        const request = parseRequest(line);
        commandId = request.command;
        if (commandId === 'exit') {
          return;
        }
        const command = getAskCommand(commandId);
        const strippedArgs = parseGlobalArgs(request.args).args;
        const args = strippedArgs.includes('--json') ? strippedArgs : [...strippedArgs, '--json'];
        const previousExitCode = process.exitCode;
        try {
          await command.run(args);
        } finally {
          process.exitCode = previousExitCode;
        }
      } catch (error) {
        write(serializeMachineOutput(machineError(commandId, error)));
      }
    }
  });
}

export async function runJsonSession(
  args: string[],
  input: Readable = process.stdin
): Promise<void> {
  const { values } = parseArgs({
    args,
    allowPositionals: false,
    options: {
      ...querySourceOptions,
      json: { type: 'boolean' },
    },
  });
  if (!values.json) {
    throw new CliError('Session mode requires --json.', 'usage');
  }
  if (values.db && ids(values['db-run']).length === 0) {
    throw missingSelection('JSON session mode requires explicit --db-run values instead of --db.');
  }

  const previousNonInteractive = isNonInteractive();
  setNonInteractive(true);
  try {
    await withReusableQuerySources(async () => {
      await withQuerySources(values, inputDatabaseRunIds, async () => {
        const lines = createInterface({ input, crlfDelay: Infinity });
        await runJsonSessionRequests(lines);
      });
    });
  } finally {
    setNonInteractive(previousNonInteractive);
  }
}

export const jsonSessionCommand: AskCommand = {
  id: 'session',
  explanation: 'Runs multiple JSON commands with shared query sources.',
  usage: jsonSessionUsage,
  options: sessionOptions,
  outputSchema: 'schemas/machine-output.schema.json',
  promptsWhenOmitted: [],
  availableInLoop: false,
  run: runJsonSession,
};
