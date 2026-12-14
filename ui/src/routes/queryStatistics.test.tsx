// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { readFile } from 'node:fs/promises';
import { init } from '@quent/schema';
import type { QueryBundle } from '@quent/utils';
import { http, HttpResponse } from 'msw/http';
import { beforeAll, describe, expect, it, vi } from 'vite-plus/test';
import { decodeViewState } from '@/features/view-state/viewState.codec';
import { server } from '@/test/mocks/server';
import { act, renderWithRouter, screen, userEvent, waitFor, within } from '@/test/test-utils';

vi.mock('@/components/QueryPlan', async () => {
  const { useOperatorSelectionActions } = await import('@quent/hooks');
  return {
    QueryPlan() {
      const updateSelection = useOperatorSelectionActions();
      return (
        <button
          type="button"
          onClick={() =>
            updateSelection({
              type: 'replace',
              selections: [{ selectionId: 'scan', label: 'Scan', operatorIds: ['scan'] }],
            })
          }
        >
          Select Scan in plan
        </button>
      );
    },
  };
});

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
      join: {
        id: 'join',
        instance_name: 'Join partition 1',
        operator_type_name: 'Join',
        plan_id: null,
        parent_operator_ids: [],
        custom_attributes: [],
        active_span: { start: 2, end: 5 },
        statistics: { custom_statistics: [{ value: { key: 'rows', value: 150 }, quantity: null }] },
      },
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
  unique_operator_names: ['Join', 'Scan'],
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
  it('shows rankings only on Summary and opens the linked entity detail panel', async () => {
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
    const { router } = renderWithRouter({
      initialPath: '/profile/engine/engine-stats/query/query-stats/entities',
    });

    await screen.findByRole('row', { name: /Task Alpha/ });
    expect(screen.queryByRole('region', { name: 'Query summary' })).not.toBeInTheDocument();
    expect(rankedRequest).not.toHaveBeenCalled();

    const views = within(screen.getByRole('navigation', { name: 'Query views' }));
    expect(views.getAllByRole('link').map(link => link.textContent)).toEqual([
      'Summary',
      'Timeline',
      'Operators',
      'Entities',
    ]);
    await user.click(views.getByRole('link', { name: 'Summary' }));
    const summary = within(await screen.findByRole('region', { name: 'Query summary' }));
    expect(summary.getByText('Trace duration')).toBeInTheDocument();
    expect(summary.queryByRole('heading', { name: 'Query summary' })).not.toBeInTheDocument();
    expect(router.state.location.pathname).toBe(
      '/profile/engine/engine-stats/query/query-stats/summary'
    );
    const activeTime = within(screen.getByRole('region', { name: 'Active time by operator type' }));
    const [first, second] = activeTime.getAllByRole('listitem');
    expect(first).toHaveTextContent(/Scan.*6\.00s/);
    expect(second).toHaveTextContent(/Join.*3\.00s/);
    const leaders = within(screen.getByRole('region', { name: 'Top operator per statistic' }));
    expect(leaders.getByText('Scan partition 1')).toBeInTheDocument();
    expect(leaders.getByText('Minimum').nextElementSibling).toHaveTextContent('150');
    expect(leaders.getByText('Average').nextElementSibling).toHaveTextContent('175');
    expect(leaders.getByText('Reported by').nextElementSibling).toHaveTextContent('2');
    const leaderResults = leaders.getByRole('group', {
      name: 'Top operator per statistic results',
    });
    leaderResults.focus();
    expect(leaderResults).toHaveFocus();
    await screen.findByRole('link', { name: 'Task Alpha' });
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

    await user.click(screen.getByRole('button', { name: 'Select Scan in plan' }));
    expect(activeTime.getAllByRole('listitem')).toHaveLength(1);
    expect(leaders.getByText('Reported by').nextElementSibling).toHaveTextContent('1');
    await waitFor(() =>
      expect(rankedRequest).toHaveBeenCalledWith(
        expect.objectContaining({
          entry: expect.objectContaining({ application: { operator_ids: ['scan'] } }),
        })
      )
    );

    await user.click(screen.getByRole('button', { name: 'Copy Link' }));
    const search = new URL(await navigator.clipboard.readText()).searchParams.get('s');
    expect(search).not.toBeNull();
    expect(decodeViewState(search!)).toMatchObject({
      ok: true,
      value: {
        data: {
          route: { engineId: 'engine-stats', queryId: 'query-stats', tab: 'summary' },
          selection: { operatorNodeIds: ['scan'] },
        },
      },
    });

    await user.click(screen.getByRole('button', { name: 'Clear all filters' }));
    expect(activeTime.getAllByRole('listitem')).toHaveLength(2);
    await act(async () => {
      await router.navigate({
        to: '/profile/engine/$engineId/query/$queryId/summary',
        params: { engineId: 'engine-stats', queryId: 'query-stats' },
        search: { s: search! },
      });
    });
    const restoredActiveTime = within(
      await screen.findByRole('region', { name: 'Active time by operator type' })
    );
    expect(restoredActiveTime.getAllByRole('listitem')).toHaveLength(1);
    await user.click(await screen.findByRole('link', { name: 'Task Alpha' }));
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Copy ID' })).toBeInTheDocument()
    );
    expect(screen.queryByRole('region', { name: 'Query summary' })).not.toBeInTheDocument();
  });
});
