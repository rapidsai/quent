// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

import { openSchema, openSchemaFromYaml } from '@quent/schema';

import { serveLocalSchemaWasm } from '../../tests/local-wasm.mjs';

serveLocalSchemaWasm(import.meta.resolve('@quent/schema/schema.wasm'));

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
  const schema = await openSchemaFromYaml(source);
  assert.equal(schema.entities.length, entityCount, name);
  assert.equal(typeof schema.entities[0].path.name, 'string', name);
  assert.ok(Array.isArray(schema.entities[0].path.namespace), name);
  if (name === 'simulator') {
    assert.ok(!schema.entities.some(({ path }) => path.name === 'QueryGroup'));
    const query = schema.entities.find(({ path }) => path.name === 'Query');
    const registered = query.events.find((event) => event.name === 'registered');
    assert.equal(
      registered.field('custom_attributes').dataType.kind,
      'dynamicRecord',
    );
    assert.equal(
      registered.field('parent').dataType.referenceTarget.name,
      'Engine',
    );
  }
}

const osSchema = await openSchemaFromYaml(`
quent: "0.2.0"
model: OsRecords
entities:
  Process:
    events:
      started:
        attributes:
          - process: quent::os::Process
`);
const processRecord = osSchema.record('quent::os::Process');
assert.ok(processRecord);
const processPath = processRecord.path;
assert.equal(osSchema.record(['quent', 'os', 'Process']).path.name, 'Process');
assert.equal(osSchema.record(processPath).path.name, 'Process');
assert.equal(processPath.toString(), 'quent::os::Process');
assert.equal(osSchema.record('quent::::Process'), undefined);

const processEntity = osSchema.entity(['Process']);
assert.ok(processEntity);
const entityPath = processEntity.path;
assert.equal(osSchema.entity('Process').path.name, 'Process');
assert.equal(osSchema.entity(entityPath).path.name, 'Process');
assert.equal(entityPath.toString(), 'Process');

await assert.rejects(
  () => openSchemaFromYaml('quent: "0.2.0"\nmodel: broken\nentities: ['),
  Error,
);

const annotations = { constraints: [], metadata: [] };
const entity = { path: { namespace: [], name: 'Worker' }, events: [], annotations };
const model = { name: 'Model', entities: [entity], records: [], annotations };
await assert.rejects(openSchema(model), /declares no events/);

entity.events.push({ name: 'started', cardinality: 'Once', payload: [], annotations });
await assert.rejects(openSchema({ ...model, entities: [entity, entity] }), /duplicate type path/);
entity.annotations = { ...annotations, constraints: [{ name: 'quent.fsm.v0.1.0', data: null }] };
await assert.rejects(openSchema(model), /fsm/i);
