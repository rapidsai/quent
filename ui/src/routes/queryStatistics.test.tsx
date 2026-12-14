// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { readFile } from 'node:fs/promises';
import { init } from '@quent/schema';
import type { QueryBundle } from '@quent/utils';
import { http, HttpResponse } from 'msw/http';
import { beforeAll, describe, expect, it, vi } from 'vite-plus/test';
import { server } from '@/test/mocks/server';
import { renderWithRouter, screen, userEvent, waitFor } from '@/test/test-utils';

vi.mock('@/components/QueryPlan', () => ({ QueryPlan: () => null }));

const api = 'http://localhost:8000/api/engines/engine-stats';
const queryBundle = {
  query_id: 'query-stats',
  start_time_unix_ns: 0,
  duration_s: 10,
  entities: {
    engine: {
      id: 'engine-stats',
      instance_name: 'Test engine',
      start_time_unix_ns: null,
      duration_s: null,
      implementation: null,
      custom_attributes: [],
    },
    query: {
      id: 'query-stats',
      instance_name: 'Test query',
      custom_attributes: [],
      start_unix_ns: null,
      planning_s: 0,
      executing_s: 1,
      completed_s: 8,
    },
    operators: {
      scan: {
        id: 'scan',
        instance_name: 'Scan partition 1',
        operator_type_name: 'Scan',
        plan_id: null,
        parent_operator_ids: [],
        custom_attributes: [],
        active_span: { start: 1, end: 7 },
        statistics: { custom_statistics: [{ value: { key: 'rows', value: 200 }, quantity: null }] },
      },
    },
    workers: {},
    plans: {},
    ports: {},
    resource_types: {},
    resource_group_types: {},
    resources: {
      gpu: { id: 'gpu', instance_name: 'GPU', type_name: 'GPU', parent_group_id: '' },
    },
    resource_groups: {},
    recorded_fsm_paths: [],
  },
  plan_tree: { id: 'plan', worker: null, children: [] },
  resource_tree: { Resource: { Resource: 'gpu' } },
  unique_operator_names: ['Scan'],
  quantity_specs: {},
  schema: {
    name: 'Test',
    annotations: { docs: null, constraints: [], metadata: [] },
    records: [],
    entities: [],
  },
} satisfies Omit<QueryBundle, 'start_time_unix_ns'> & { start_time_unix_ns: number };

const result = {
  items: [
    {
      entity: {
        id: 'entity-stats',
        instance_name: 'Task Alpha',
        type_name: 'Task',
        transitions: [],
        operator_id: 'scan',
      },
      usage_duration_s: 4,
    },
  ],
  total: 1,
};

beforeAll(async () => {
  await init(await readFile(new URL(import.meta.resolve('@quent/schema/schema.wasm'))));
});

describe('query statistics navigation', () => {
  it('lazily loads rankings and opens the linked entity detail panel', async () => {
    const rankedRequest = vi.fn();
    server.use(
      http.get('http://localhost:8000/api/engines', () =>
        HttpResponse.json({ items: [queryBundle.entities.engine] })
      ),
      http.get(`${api}/query/query-stats`, () => HttpResponse.json(queryBundle)),
      http.get(`${api}/queries`, () => HttpResponse.json({ items: [queryBundle.entities.query] })),
      http.post(`${api}/entities`, async ({ request }) => {
        const body = (await request.json()) as { entry: { page: { max: number } } };
        if (body.entry.page.max === 5) {
          rankedRequest(body);
        }
        return HttpResponse.json(result);
      })
    );
    const user = userEvent.setup();
    renderWithRouter({ initialPath: '/profile/engine/engine-stats/query/query-stats/entities' });

    await screen.findByRole('row', { name: /Task Alpha/ });
    expect(rankedRequest).not.toHaveBeenCalled();

    await user.click(screen.getByText('Query statistics'));
    expect(await screen.findByText('Scan partition 1')).toBeInTheDocument();
    expect(screen.getByText('6.00s')).toBeInTheDocument();
    const link = await screen.findByRole('link', { name: 'Task Alpha' });
    expect(rankedRequest).toHaveBeenCalledWith(
      expect.objectContaining({
        app_params: { query_id: 'query-stats' },
        entry: expect.objectContaining({
          window: { start: 0, end: 10 },
          sort: { key: 'UsageDuration', dir: 'Desc' },
          page: { max: 5, page: 0 },
        }),
      })
    );

    await user.click(link);
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Copy ID' })).toBeInTheDocument()
    );
  });
});
