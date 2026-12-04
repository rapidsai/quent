// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { readdir, readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import { describe, expect, it } from 'vitest';
import { machineError, machineResult } from './machineOutput';

const schemaDirectory = fileURLToPath(new URL('../schemas', import.meta.url));

describe('published JSON Schemas', () => {
  it('compiles every checked-in schema', async () => {
    const ajv = new Ajv2020({ strict: true });
    const files = (await readdir(schemaDirectory)).filter(file => file.endsWith('.json'));
    expect(files.length).toBeGreaterThanOrEqual(7);
    for (const file of files) {
      const schema = JSON.parse(await readFile(`${schemaDirectory}/${file}`, 'utf8'));
      expect(ajv.validateSchema(schema), `${file}: ${ajv.errorsText()}`).toBe(true);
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

  it('validates representative command outputs', async () => {
    const ajv = new Ajv2020({ strict: true });
    const examples = [
      [
        'capabilities-output.schema.json',
        machineResult('capabilities', {
          schemaVersion: 1,
          machineOutputSchemaVersion: 3,
          globalOptions: [],
          commands: [],
          exitCodes: {},
          schemas: {},
        }),
      ],
      [
        'doctor-output.schema.json',
        machineResult('doctor', {
          healthy: true,
          checks: [{ id: 'node', status: 'ok', message: 'ready' }],
        }),
      ],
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
      [
        'regression-rank-output.schema.json',
        machineResult('regression-rank', {
          evidence: {},
          sources: {},
          catalogHints: {},
          result: {
            alignment: {},
            rankClass: 'hot',
            groups: [],
            warmup: {},
            hot: {},
            all: {},
            unmatchedBaseline: [],
            unmatchedCandidate: [],
            ambiguousBaseline: [],
            ambiguousCandidate: [],
            limitations: [],
          },
          limitations: [],
        }),
      ],
      [
        'raw-evidence-output.schema.json',
        machineResult('resources', {
          evidence: { class: 'observed', explanation: 'Observed response.' },
          source: { id: 'local', label: 'local', appBaseUrl: 'http://localhost:8080' },
          engineId: 'engine-1',
          queryId: 'query-1',
          request: null,
          response: {},
          limitations: [],
        }),
      ],
    ] as const;
    for (const [file, output] of examples) {
      const schema = JSON.parse(await readFile(`${schemaDirectory}/${file}`, 'utf8'));
      const validate = ajv.compile(schema);
      expect(validate(output), `${file}: ${ajv.errorsText(validate.errors)}`).toBe(true);
    }
  });
});
