// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

import {
  initSync,
  parse_schema_json,
} from '../wasm/quent_yaml.js';

const wasm = await readFile(
  new URL('../wasm/quent_yaml_bg.wasm', import.meta.url),
);
initSync({ module: wasm });

const examples = [
  ['simple', 3],
  ['hello', 1],
  ['dynamo-inference', 23],
  ['simulator', 13],
  ['sirius', 16],
];

for (const [name, entityCount] of examples) {
  const source = await readFile(
    new URL(`../src/models/${name}.yaml`, import.meta.url),
    'utf8',
  );
  const schema = JSON.parse(parse_schema_json(source));
  assert.equal(schema.entities.length, entityCount, name);
  assert.equal(typeof schema.entities[0].path.name, 'string', name);
  assert.ok(Array.isArray(schema.entities[0].path.namespace), name);
  if (name === 'simulator') {
    assert.ok(!schema.entities.some(({ path }) => path.name === 'QueryGroup'));
    const query = schema.entities.find(({ path }) => path.name === 'Query');
    const registered = query.events.find((event) => event.name === 'registered');
    assert.equal(
      registered.payload.find((field) => field.name === 'custom_attributes').ty,
      'DynamicRecord',
    );
    assert.equal(
      registered.payload.find((field) => field.name === 'parent').ty.EntityRef.annotations
        .constraints.find((entry) => entry.name === 'quent.ref-target.v0.1.0').data,
      'Engine',
    );
  }
}

const osSchema = JSON.parse(parse_schema_json(`
quent: "0.2.0"
model: OsRecords
entities:
  Process:
    events:
      started:
        attributes:
          - process: quent::os::Process
`));
assert.ok(osSchema.records.some(({ path }) => (
  path.name === 'Process' && path.namespace.join('::') === 'quent::os'
)));

assert.throws(
  () => parse_schema_json('quent: "0.2.0"\nmodel: broken\nentities: ['),
  /editor\.yaml/,
);
