// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { readFile } from 'node:fs/promises';
import { init } from '@quent/schema';
import { beforeAll, describe, expect, it, vi } from 'vite-plus/test';
import { inspectQuerySchema } from './querySchema';

function annotations(name?: string, data?: unknown) {
  return {
    docs: null,
    constraints: name ? [{ name, data: JSON.stringify(data) }] : [],
    metadata: [],
  };
}

function event(name: string) {
  return { name, cardinality: 'Once', payload: [], annotations: annotations() };
}

function state(name: string) {
  return { ...event(name), payload: [{ name: 'seq', ty: 'U16', annotations: annotations() }] };
}

const schema = {
  name: 'Test',
  annotations: annotations(),
  records: [],
  entities: [
    {
      path: { namespace: [], name: 'Task' },
      events: [event('unrelated')],
      annotations: annotations(),
    },
    {
      path: { namespace: ['Workload'], name: 'Task' },
      events: [state('start'), state('end')],
      annotations: annotations('quent.fsm.v0.1.0', {
        initial_state: 'start',
        transitions: [{ source: 'start', target: 'end' }],
        exit_from_states: { state: 'end', others: [] },
      }),
    },
    {
      path: { namespace: ['Workload'], name: 'Setup' },
      events: [state('preparing'), state('ready')],
      annotations: annotations('quent.fsm.v0.1.0', {
        initial_state: 'preparing',
        transitions: [{ source: 'preparing', target: 'ready' }],
        exit_from_states: { state: 'ready', others: [] },
      }),
    },
    {
      path: { namespace: ['Hardware'], name: 'Channel' },
      events: [event('declare')],
      annotations: annotations('quent.resource.v0.1.0', {
        definition: { packets: { kind: 'rate', bounded: false } },
      }),
    },
    {
      path: { namespace: ['Hardware'], name: 'Slot' },
      events: [event('declare')],
      annotations: annotations('quent.resource.v0.1.0', { definition: {} }),
    },
  ],
};

const bundle = {
  schema,
  entities: {
    resource_types: {
      link: {
        schema_path: 'Hardware::Channel',
        capacity_quantities: { packets: 'packet_count' },
        display_order: [{ Type: 'Workload::Task' }],
      },
      slot: {
        schema_path: 'Hardware::Slot',
        capacity_quantities: { unit: 'unit' },
        display_order: [],
      },
    },
    resources: {
      'link-0': {
        id: 'link-0',
        instance_name: 'Link 0',
        type_name: 'link',
        parent_group_id: 'worker-0',
      },
    },
    recorded_fsm_paths: ['Workload::Task'],
  },
};

beforeAll(async () => {
  await init(await readFile(new URL(import.meta.resolve('@quent/schema/schema.wasm'))));
});

describe('inspectQuerySchema', () => {
  it('caches in-flight and normalized data by bundle identity', async () => {
    const pending = inspectQuerySchema(bundle);
    expect(inspectQuerySchema(bundle)).toBe(pending);
    const declarations = await pending;
    expect(await inspectQuerySchema(bundle)).toBe(declarations);
    expect(await inspectQuerySchema({ ...bundle })).not.toBe(declarations);
  });

  it('releases the inspector after deriving FSM data', async () => {
    const schemaModule = await import('@quent/schema');
    const inspector = await schemaModule.openSchema(schema);
    const free = vi.spyOn(inspector, 'free');
    const open = vi.spyOn(schemaModule, 'openSchema').mockResolvedValueOnce(inspector);
    try {
      const declarations = await inspectQuerySchema({ ...bundle });
      expect(declarations.fsmStateNames.get('Workload::Task')).toEqual(['start', 'end']);
      expect(free).toHaveBeenCalledOnce();
    } finally {
      open.mockRestore();
    }
  });

  it('returns only normalized FSM data', async () => {
    const declarations = await inspectQuerySchema(bundle);
    expect(declarations.fsmStateNames.get('Workload::Task')).toEqual(['start', 'end']);
  });

  it('looks up capacity declarations for a recorded resource', async () => {
    const declarations = await inspectQuerySchema(bundle);
    expect(declarations.capacitiesForResource('link-0')).toBe(
      declarations.resourceCapacities.get('link')
    );
    expect(declarations.capacitiesForResource('absent')).toBeUndefined();
  });

  it('keeps the palette inputs stable when recorded FSM types change', async () => {
    const first = await inspectQuerySchema(bundle);
    const otherRecording = {
      ...bundle,
      entities: { ...bundle.entities, resources: {}, recorded_fsm_paths: ['Workload::Setup'] },
    };
    const second = await inspectQuerySchema(otherRecording);
    expect(first.fsmStateNames).toEqual(
      new Map([
        ['Workload::Task', ['start', 'end']],
        ['Workload::Setup', ['preparing', 'ready']],
      ])
    );
    expect(second.fsmStateNames).toEqual(first.fsmStateNames);
  });

  it('resolves resource declarations without query instances', async () => {
    const declarations = await inspectQuerySchema({
      ...bundle,
      entities: { ...bundle.entities, resources: {} },
    });
    expect(declarations.resourceCapacities.get('link')).toEqual([
      { name: 'packets', kind: 'Rate', quantity: 'packet_count' },
    ]);
    expect(declarations.resourceCapacities.get('slot')).toEqual([
      { name: 'unit', kind: 'Occupancy', quantity: 'unit' },
    ]);
  });

  it('does not discard good declarations for broken resource or FSM mappings', async () => {
    const mismatched = {
      ...bundle,
      entities: {
        ...bundle.entities,
        resource_types: {
          ...bundle.entities.resource_types,
          broken: { ...bundle.entities.resource_types.link, schema_path: 'Task' },
          unused: { ...bundle.entities.resource_types.link, schema_path: 'Missing' },
        },
        resources: {
          ...bundle.entities.resources,
          bad: { ...bundle.entities.resources['link-0'], id: 'bad', type_name: 'broken' },
        },
        recorded_fsm_paths: ['Task'],
      },
    };
    const declarations = await inspectQuerySchema(mismatched);
    expect(declarations.capacitiesForResource('link-0')).toHaveLength(1);
    expect(declarations.capacitiesForResource('bad')).toBeUndefined();
    expect([...declarations.resourceErrors.keys()]).toEqual(['broken']);
    expect(declarations.fsmStateNames.get('Workload::Task')).toEqual(['start', 'end']);
    expect(declarations.fsmStateNames.has('Task')).toBe(false);
  });

  it('rejects invalid schemas without caching the failure', async () => {
    const invalid = { ...bundle, schema: {} };
    const failed = inspectQuerySchema(invalid);
    await expect(failed).rejects.toThrow();
    const retry = inspectQuerySchema(invalid);
    expect(retry).not.toBe(failed);
    await expect(retry).rejects.toThrow();
  });
});
