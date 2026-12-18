// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { queryBundleQueryOptions } from '@quent/client';
import { init } from '@quent/schema';
import type { QueryBundle } from '@quent/utils';
import { http, HttpResponse } from 'msw/http';
import { beforeAll, describe, expect, it, vi } from 'vite-plus/test';
import { decodeViewState, encodeViewState } from '@/features/view-state/viewState.codec';
import { applicationViewStateRepository } from '@/features/view-state/viewState.repository';
import { readViewStateField } from '@/features/view-state/viewState.fields';
import { queryClient } from '@/lib/queryClient';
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
        statistics: {
          custom_statistics: [
            { value: { key: 'rows', value: 150 }, quantity: null },
            { value: { key: 'bytes', value: 512 }, quantity: null },
            { value: { key: 'score', value: -5 }, quantity: null },
          ],
        },
      },
      scan: {
        id: 'scan',
        instance_name: 'Scan partition 1',
        operator_type_name: 'Scan',
        plan_id: null,
        parent_operator_ids: [],
        custom_attributes: [],
        active_span: { start: 1, end: 7 },
        statistics: {
          custom_statistics: [
            { value: { key: 'rows', value: 200 }, quantity: null },
            { value: { key: 'batches', value: 4 }, quantity: null },
          ],
        },
      },
      scan2: {
        id: 'scan2',
        instance_name: 'Scan partition 2',
        operator_type_name: 'Scan',
        plan_id: null,
        parent_operator_ids: [],
        custom_attributes: [],
        active_span: { start: 2, end: 4 },
        statistics: {
          custom_statistics: [
            { value: { key: 'rows', value: 50 }, quantity: null },
            { value: { key: 'batches', value: 2 }, quantity: null },
          ],
        },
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
        transitions: [
          { name: 'Ready', timestamp: 1, usages: [], attributes: [], derived_attributes: [] },
          { name: 'Running', timestamp: 2, usages: [], attributes: [], derived_attributes: [] },
          { name: 'Done', timestamp: 6, usages: [], attributes: [], derived_attributes: [] },
        ],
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
  it('restores ordered statistic cards from a copied link and from autosave across tabs', async () => {
    const scope = { engineId: 'engine-stats', queryId: 'query-stats' };
    const path = '/profile/engine/engine-stats/query/query-stats';
    await applicationViewStateRepository.remove(scope);
    server.use(
      http.get('http://localhost:8000/api/engines', () =>
        HttpResponse.json({ items: [queryBundle.entities.engine] })
      ),
      http.get(`${api}/query/query-stats`, () => HttpResponse.json(queryBundle)),
      http.get(`${api}/queries`, () => HttpResponse.json({ items: [queryBundle.entities.query] })),
      http.post(`${api}/entities`, () => HttpResponse.json(result))
    );
    const user = userEvent.setup();
    const current = renderWithRouter({ initialPath: `${path}/summary` });
    await screen.findByRole('button', { name: 'Copy Link' });
    await user.click(screen.getByRole('combobox', { name: 'Operator statistic cards' }));
    await user.click(screen.getByRole('option', { name: 'score' }));
    await user.click(screen.getByRole('option', { name: 'rows' }));
    await user.keyboard('{Escape}');
    await user.click(screen.getByRole('combobox', { name: 'Aggregation for rows' }));
    await user.keyboard('{Home}{ArrowDown}{ArrowDown}{Enter}');

    const expectCards = () => {
      const cards = within(screen.getByLabelText('Selected operator statistics'));
      expect(cards.getAllByRole('term').map(term => term.textContent)).toEqual(['score', 'rows']);
      expect(cards.getByRole('combobox', { name: 'Aggregation for score' })).toHaveTextContent(
        'Sum'
      );
      expect(cards.getByRole('combobox', { name: 'Aggregation for rows' })).toHaveTextContent(
        'Max'
      );
    };
    await waitFor(expectCards);
    await user.click(screen.getByRole('button', { name: 'Copy Link' }));
    const search = new URL(await navigator.clipboard.readText()).searchParams.get('s')!;
    const copied = decodeViewState(search);
    const savedSummary = copied.ok ? readViewStateField(copied.value, 'summary') : undefined;
    expect(savedSummary).toEqual({
      statistics: [
        { key: expect.stringContaining('score'), aggregation: 'sum' },
        { key: expect.stringContaining('rows'), aggregation: 'max' },
      ],
    });

    await user.click(await screen.findByRole('link', { name: 'Task Alpha' }));
    await screen.findByRole('button', { name: 'Copy ID' });
    window.dispatchEvent(new Event('pagehide'));
    current.unmount();

    const refreshed = renderWithRouter({ initialPath: `${path}/entities` });
    await screen.findByRole('row', { name: /Task Alpha/ });
    await user.click(screen.getByRole('link', { name: 'Summary' }));
    await screen.findByLabelText('Selected operator statistics');
    expectCards();
    refreshed.unmount();

    await applicationViewStateRepository.remove(scope);
    if (!savedSummary) {
      throw new Error('Expected a v3 link with Summary statistics');
    }
    const staleLink = encodeViewState({
      route: { ...scope, tab: 'summary' },
      summary: {
        statistics: [...savedSummary.statistics, { key: 'removed-statistic', aggregation: 'sum' }],
      },
    });
    if (!staleLink.ok) {
      throw new Error(staleLink.message);
    }
    const linked = renderWithRouter({
      initialPath: `${path}/summary?s=${encodeURIComponent(staleLink.value)}`,
    });
    await screen.findByLabelText('Selected operator statistics');
    expectCards();
    await user.click(screen.getByRole('button', { name: 'Copy Link' }));
    const recopied = decodeViewState(
      new URL(await navigator.clipboard.readText()).searchParams.get('s')!
    );
    expect(recopied.ok && readViewStateField(recopied.value, 'summary')).toEqual(savedSummary);
    linked.unmount();
    await applicationViewStateRepository.remove(scope);
  });

  it('opens the entity panel without losing in-app cards when they exceed the link limit', async () => {
    const scope = { engineId: 'engine-stats', queryId: 'query-stats' };
    await applicationViewStateRepository.remove(scope);
    const bundleQuery = queryBundleQueryOptions(scope);
    queryClient.removeQueries(bundleQuery);
    const key = createHash('shake256', { outputLength: 36_000 }).update('stat').digest('hex');
    const scan = queryBundle.entities.operators.scan;
    const bundle = {
      ...queryBundle,
      entities: {
        ...queryBundle.entities,
        operators: {
          ...queryBundle.entities.operators,
          scan: {
            ...scan,
            statistics: {
              custom_statistics: [{ value: { key, value: 1 }, quantity: null }],
            },
          },
        },
      },
    };
    server.use(
      http.get('http://localhost:8000/api/engines', () =>
        HttpResponse.json({ items: [bundle.entities.engine] })
      ),
      http.get(`${api}/query/query-stats`, () => HttpResponse.json(bundle)),
      http.get(`${api}/queries`, () => HttpResponse.json({ items: [bundle.entities.query] })),
      http.post(`${api}/entities`, () => HttpResponse.json(result))
    );
    const user = userEvent.setup();
    const current = renderWithRouter({
      initialPath: '/profile/engine/engine-stats/query/query-stats/summary',
    });
    await screen.findByRole('button', { name: 'Copy Link' });
    await user.click(await screen.findByRole('combobox', { name: 'Operator statistic cards' }));
    await user.click(screen.getByRole('button', { name: 'All' }));
    await user.keyboard('{Escape}');
    const entityLink = await screen.findByRole('link', { name: 'Task Alpha' });
    const search = new URL(entityLink.getAttribute('href')!, location.href).searchParams.get('s')!;
    const decoded = decodeViewState(search);
    expect(decoded.ok && readViewStateField(decoded.value, 'summary')).toBeUndefined();
    expect(decoded.ok && readViewStateField(decoded.value, 'entities')?.selectedEntityId).toBe(
      result.items[0].entity.id
    );
    await user.click(entityLink);
    await screen.findByRole('button', { name: 'Copy ID' });
    await user.click(screen.getByRole('link', { name: 'Summary' }));
    expect(
      within(await screen.findByLabelText('Selected operator statistics')).getAllByRole('term')
    ).toHaveLength(5);
    current.unmount();
    queryClient.removeQueries(bundleQuery);
    await applicationViewStateRepository.remove(scope);
  });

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

    const navigation = screen.getByRole('navigation', { name: 'Query views' });
    const views = within(navigation);
    expect(views.getAllByRole('link').map(link => link.textContent)).toEqual([
      'Summary',
      'Timeline',
      'Operators',
      'Entities',
    ]);
    await user.click(views.getByRole('link', { name: 'Summary' }));
    const summary = within(await screen.findByRole('region', { name: 'Query summary' }));
    expect(screen.getByRole('navigation', { name: 'Query views' })).toBe(navigation);
    expect(summary.getByText('Trace duration')).toBeInTheDocument();
    expect(summary.queryByRole('heading', { name: 'Query summary' })).not.toBeInTheDocument();
    expect(router.state.location.pathname).toBe(
      '/profile/engine/engine-stats/query/query-stats/summary'
    );
    const activeTime = within(screen.getByRole('region', { name: 'Active time by operator type' }));
    const spanDescription =
      'Sum of recorded spans, which can overlap. Bars compare with the top type. Logical operators are excluded when their physical operators are included.';
    expect(screen.queryByText(spanDescription)).not.toBeInTheDocument();
    const activeTimeInfo = activeTime.getByRole('button', {
      name: 'About Active time by operator type',
    });
    activeTimeInfo.focus();
    await user.keyboard('{Enter}');
    const spanInfo = screen.getByRole('dialog', { name: 'Active time by operator type' });
    expect(spanInfo).toHaveAccessibleDescription(spanDescription);
    await user.keyboard('{Escape}');
    expect(spanInfo).not.toBeInTheDocument();
    expect(activeTimeInfo).toHaveFocus();

    for (const [title, description] of [
      ['Longest-running entities', /longest single resource use.*time spent in each state/],
      ['Statistics by operator type', /operators of the same type/],
    ] as const) {
      await user.click(screen.getByRole('button', { name: `About ${title}` }));
      expect(screen.getByRole('dialog', { name: title })).toHaveAccessibleDescription(description);
      await user.keyboard('{Escape}');
    }
    const [first, second] = activeTime.getAllByRole('listitem');
    expect(first).toHaveTextContent(/Scan.*8\.00s/);
    expect(second).toHaveTextContent(/Join.*3\.00s/);
    const chart = within(screen.getByRole('group', { name: 'Active time shares' }));
    expect(chart.getAllByRole('img')).toHaveLength(2);
    expect(screen.queryByRole('list', { name: 'Active time shares' })).not.toBeInTheDocument();
    const scanTime = chart.getByRole('img', { name: 'Scan: 8.00s (72.7%)' });
    const joinTime = chart.getByRole('img', { name: 'Join: 3.00s (27.3%)' });
    expect(scanTime.getAttribute('stroke')).not.toBe(joinTime.getAttribute('stroke'));
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    await user.hover(scanTime);
    expect(screen.getByRole('tooltip')).toHaveTextContent('Scan: 8.00s (72.7%)');
    expect(joinTime).toHaveAttribute('opacity', '0.45');
    await user.unhover(scanTime);
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    act(() => joinTime.focus());
    expect(screen.getByRole('tooltip')).toHaveTextContent('Join: 3.00s (27.3%)');
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    const rowsChart = within(screen.getByRole('group', { name: 'rows shares' }));
    const statistics = within(screen.getByRole('region', { name: 'Statistics by operator type' }));
    expect(
      statistics
        .getAllByRole('figure')
        .map(figure => figure.querySelector('figcaption')?.textContent)
    ).toEqual(['Active time', 'rows', 'batches', 'bytes', 'score']);
    expect(statistics.getByRole('figure', { name: 'batches' })).toHaveTextContent(
      '2 operators reporting'
    );
    expect(rowsChart.getAllByRole('img')).toHaveLength(2);
    expect(rowsChart.getByRole('img', { name: 'Scan: 250.00 (62.5%)' })).toHaveAttribute(
      'stroke',
      scanTime.getAttribute('stroke')
    );
    const scoreChart = within(screen.getByRole('figure', { name: 'score' }));
    expect(scoreChart.getByText('Slices sum absolute values by type.')).toBeInTheDocument();
    expect(scoreChart.getByRole('img', { name: 'Join: 5 (100%)' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'By operator type' })).toHaveAttribute(
      'aria-pressed',
      'true'
    );
    await user.click(screen.getByRole('button', { name: 'Top per statistic' }));
    expect(screen.queryByRole('group', { name: 'Active time shares' })).not.toBeInTheDocument();
    const leaders = within(screen.getByRole('region', { name: 'Top operator per statistic' }));
    await user.click(leaders.getByRole('button', { name: 'About Top operator per statistic' }));
    expect(
      screen.getByRole('dialog', { name: 'Top operator per statistic' })
    ).toHaveAccessibleDescription(/Highest value, plus a breakdown/);
    await user.keyboard('{Escape}');
    const rowLeader = within(leaders.getByText('rows').closest('li')!);
    expect(rowLeader.getByText('Scan partition 1')).toBeInTheDocument();
    expect(rowLeader.getByText('Minimum').nextElementSibling).toHaveTextContent('50');
    expect(rowLeader.getByText('Average').nextElementSibling).toHaveTextContent('133');
    expect(rowLeader.getByText('Reported by').nextElementSibling).toHaveTextContent('3');
    const leaderResults = leaders.getByRole('group', {
      name: 'Top operator per statistic results',
    });
    leaderResults.focus();
    expect(leaderResults).toHaveFocus();
    const taskLink = await screen.findByRole('link', { name: 'Task Alpha' });
    const entityRow = within(taskLink.closest('li')!);
    expect(entityRow.getByText('Task').parentElement).toBe(taskLink.parentElement);
    expect(entityRow.getByText('4.00s')).toBeInTheDocument();
    const states = within(entityRow.getByRole('group', { name: 'FSM state breakdown' }));
    expect(states.getByRole('img', { name: 'Running: 4.00s (80%)' })).toBeInTheDocument();
    expect(states.getByRole('img', { name: 'Ready: 1.00s (20%)' })).toBeInTheDocument();
    expect(states.getByText('Running').parentElement).toHaveTextContent(/Running.*80%/);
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
    expect(rowLeader.getByText('Reported by').nextElementSibling).toHaveTextContent('1');
    await user.click(screen.getByRole('button', { name: 'By operator type' }));
    const filteredChart = within(screen.getByRole('group', { name: 'Active time shares' }));
    expect(filteredChart.getAllByRole('img')).toHaveLength(1);
    expect(filteredChart.getByRole('img', { name: 'Scan: 6.00s (100%)' })).toBeInTheDocument();
    expect(screen.queryByRole('figure', { name: 'score' })).not.toBeInTheDocument();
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
