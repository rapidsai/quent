// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { readdir, readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import { describe, expect, it, vi } from 'vitest';
import { askCommandRegistry } from './askCommands';
import { capabilitiesCommand } from './capabilitiesCommand';
import { runDoctor } from './doctorCommand';
import { ASK_OUTPUT_SCHEMA_VERSION, machineError, machineResult } from './machineOutput';

const schemaDirectory = fileURLToPath(new URL('../schemas', import.meta.url));

async function readSchema(path: string) {
  return JSON.parse(await readFile(new URL(`../${path}`, import.meta.url), 'utf8'));
}

async function captureJson(run: () => Promise<unknown>) {
  const write = vi.spyOn(process.stdout, 'write').mockReturnValue(true);
  const previousExitCode = process.exitCode;
  try {
    await run();
    return JSON.parse(write.mock.calls.map(([chunk]) => String(chunk)).join(''));
  } finally {
    write.mockRestore();
    process.exitCode = previousExitCode;
  }
}

describe('published JSON Schemas', () => {
  it('compiles every checked-in schema', async () => {
    const ajv = new Ajv2020({ strict: true });
    const files = (await readdir(schemaDirectory)).filter(file => file.endsWith('.json'));
    expect(files.length).toBeGreaterThanOrEqual(7);
    for (const file of files) {
      const schema = JSON.parse(await readFile(`${schemaDirectory}/${file}`, 'utf8'));
      expect(ajv.validateSchema(schema), `${file}: ${ajv.errorsText()}`).toBe(true);
      expect(() => ajv.compile(schema), file).not.toThrow();
    }
  });

  it('validates success and typed error envelopes', async () => {
    const schema = JSON.parse(
      await readFile(`${schemaDirectory}/machine-output.schema.json`, 'utf8')
    );
    const validate = new Ajv2020({ strict: true }).compile(schema);

    expect(validate(machineResult('engines', []))).toBe(true);
    expect(validate(machineError('queries', new Error('failed')))).toBe(true);
  });

  it('validates real capabilities output and its advertised schemas', async () => {
    const output = await captureJson(() => capabilitiesCommand.run(['--json']));
    const ajv = new Ajv2020({ strict: true });
    const validate = ajv.compile(await readSchema(capabilitiesCommand.outputSchema));
    expect(validate(output), ajv.errorsText(validate.errors)).toBe(true);
    expect(output.data.commands.map((command: { id: string }) => command.id)).toEqual([
      ...askCommandRegistry.keys(),
    ]);
    expect(output.data.machineOutputSchemaVersion).toBe(ASK_OUTPUT_SCHEMA_VERSION);
    const root = await readSchema(output.data.schemas.root);
    for (const envelope of root.oneOf) {
      expect(envelope.properties.schemaVersion.const).toBe(ASK_OUTPUT_SCHEMA_VERSION);
    }
    await readSchema(output.data.schemas.sessionRequest);
    for (const { outputSchema } of output.data.commands) {
      const schema = await readSchema(outputSchema);
      if (outputSchema !== output.data.schemas.root) {
        expect(schema.properties.schemaVersion.const, outputSchema).toBe(ASK_OUTPUT_SCHEMA_VERSION);
      }
    }
  });

  it.each([true, false])('validates real doctor output (healthy: %s)', async healthy => {
    const output = await captureJson(() =>
      runDoctor(['--json', '--api-base', 'http://quent.test/api'], {
        fetch: async () => new Response(null, { status: healthy ? 200 : 503 }),
        nodeVersion: process.versions.node,
        environment: {},
        canAccess: async () => true,
      })
    );
    const ajv = new Ajv2020({ strict: true });
    const validate = ajv.compile(await readSchema('schemas/doctor-output.schema.json'));
    expect(validate(output), ajv.errorsText(validate.errors)).toBe(true);
    expect(output.data.healthy).toBe(healthy);
  });

  it('validates representative command outputs', async () => {
    const ajv = new Ajv2020({ strict: true });
    const examples = [
      ['discovery-output.schema.json', machineResult('engines', [])],
      [
        'analysis-output.schema.json',
        machineResult('query-structure', {
          question: { id: 'query-structure', version: 1, title: 'Query structure' },
          evidence: {},
          resolution: {},
          finding: {},
        }),
      ],
      ['query-diff-output.schema.json', machineResult('query-diff', { comparisons: [] })],
    ] as const;
    for (const [file, output] of examples) {
      const schema = JSON.parse(await readFile(`${schemaDirectory}/${file}`, 'utf8'));
      const validate = ajv.compile(schema);
      expect(validate(output), `${file}: ${ajv.errorsText(validate.errors)}`).toBe(true);
    }
  });
});
