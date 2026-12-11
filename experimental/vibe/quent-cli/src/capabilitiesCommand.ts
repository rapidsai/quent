// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { parseArgs } from 'node:util';
import { commandCapability, renderCommandUsage, type AskCommand } from './askCommand.types';
import { cliExitCodes } from './cliErrors';
import { ASK_OUTPUT_SCHEMA_VERSION, machineResult, serializeMachineOutput } from './machineOutput';

export const CAPABILITIES_SCHEMA_VERSION = 1;

const options = [{ name: 'json', type: 'boolean' as const, description: 'Emit versioned JSON.' }];

export const capabilitiesCommand: AskCommand = {
  id: 'capabilities',
  explanation: 'Describes commands, options, schemas, prompting, and exit codes.',
  usage: renderCommandUsage('capabilities', options),
  options,
  outputSchema: 'schemas/capabilities-output.schema.json',
  availableInLoop: false,
  async run(args) {
    const { values } = parseArgs({
      args,
      allowPositionals: false,
      options: { json: { type: 'boolean' } },
    });
    const { askCommandRegistry } = await import('./askCommands');
    const data = {
      schemaVersion: CAPABILITIES_SCHEMA_VERSION,
      machineOutputSchemaVersion: ASK_OUTPUT_SCHEMA_VERSION,
      globalOptions: [
        {
          name: 'non-interactive',
          type: 'boolean',
          description: 'Disable every prompt and fail when a required selection is omitted.',
        },
      ],
      commands: [...askCommandRegistry.values()].map(commandCapability),
      exitCodes: cliExitCodes,
      schemas: {
        root: 'schemas/machine-output.schema.json',
        sessionRequest: 'schemas/session-request.schema.json',
      },
    };
    if (values.json) {
      process.stdout.write(serializeMachineOutput(machineResult('capabilities', data)));
      return;
    }
    process.stdout.write(
      `${data.commands.map(command => `${command.id.padEnd(28)} ${command.explanation}`).join('\n')}\n`
    );
  },
};
