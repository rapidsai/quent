// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { queryBundleQueryOptions } from '@quent/client';
import type { EntityRef, QueryBundle } from '@quent/utils';
import { http, HttpResponse } from 'msw';
import type { ReactNode } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';
import { applicationViewStateRepository } from '@/features/view-state';
import { encodeViewState } from '@/features/view-state/viewState.codec';
import type { ViewStateTab } from '@/features/view-state/viewState.schema';
import { queryClient } from '@/lib/queryClient';
import { server } from '@/test/mocks/server';
import { cleanup, renderWithRouter, waitFor } from '@/test/test-utils';

vi.mock('@/components/NavBarNavigator', () => ({ NavBarNavigator: () => null }));
vi.mock('@/components/QueryPlan', () => ({ QueryPlan: () => null }));
vi.mock('@/contexts/QuerySchemaProvider', () => ({
  QuerySchemaProvider: ({ children }: { children: ReactNode }) => children,
}));

const SCOPE = { engineId: 'engine-1', queryId: 'query-1' };
const QUERY_PATH = `/profile/engine/${SCOPE.engineId}/query/${SCOPE.queryId}`;
const { queryKey } = queryBundleQueryOptions(SCOPE);
const QUERY_BUNDLE: QueryBundle<EntityRef> = {
  query_id: SCOPE.queryId,
  schema: {},
  duration_s: 10,
  start_time_unix_ns: 0n,
  quantity_specs: {},
  plan_tree: { id: 'plan-1', worker: null, children: [] },
  resource_tree: { ResourceGroup: { id: { ResourceGroup: 'root' }, children: [] } },
  unique_operator_names: [],
  entities: {
    engine: {
      id: SCOPE.engineId,
      instance_name: null,
      start_time_unix_ns: null,
      duration_s: null,
      custom_attributes: [],
      implementation: null,
    },
    query: {
      id: SCOPE.queryId,
      instance_name: null,
      custom_attributes: [],
      start_unix_ns: null,
      planning_s: null,
      executing_s: null,
      completed_s: null,
    },
    workers: {},
    plans: {},
    ports: {},
    operators: {},
    resource_types: {},
    resource_group_types: {},
    resources: {},
    resource_groups: {
      root: { id: 'root', instance_name: 'Root', type_name: 'Root', parent_group_id: null },
    },
    recorded_fsm_paths: [],
  },
};

async function storeViewOnTab(tab: ViewStateTab): Promise<string> {
  const encoded = encodeViewState({
    route: { ...SCOPE, tab },
    timeline: { zoomRange: { start: 0, end: 10 } },
  });
  if (!encoded.ok) {
    throw new Error('fixture failed to encode');
  }
  await applicationViewStateRepository.save(SCOPE, encoded.value);
  return encoded.value;
}

async function expectResolvedTab(
  router: ReturnType<typeof renderWithRouter>['router'],
  tab: ViewStateTab
) {
  await waitFor(() => expect(router.state.resolvedLocation?.pathname).toBe(`${QUERY_PATH}/${tab}`));
  expect(queryClient.getQueryState(queryKey)?.status).toBe('success');
}

describe('query index redirect', () => {
  beforeEach(() => {
    window.localStorage.clear();
    server.use(
      http.get(`*/api/engines/${SCOPE.engineId}/query/${SCOPE.queryId}`, () =>
        HttpResponse.json({ ...QUERY_BUNDLE, start_time_unix_ns: 0 })
      )
    );
  });

  afterEach(() => {
    cleanup();
    queryClient.removeQueries({ queryKey, exact: true });
  });

  it('reopens the tab the query was last left on', async () => {
    await storeViewOnTab('operators');
    const { router } = renderWithRouter({ initialPath: QUERY_PATH });

    await expectResolvedTab(router, 'operators');
  });

  it('opens the timeline when nothing is stored', async () => {
    const { router } = renderWithRouter({ initialPath: QUERY_PATH });

    await expectResolvedTab(router, 'timeline');
  });

  it('ignores the stored tab when opening a shared link', async () => {
    const stored = await storeViewOnTab('operators');
    const { router } = renderWithRouter({ initialPath: `${QUERY_PATH}?s=${stored}` });

    await expectResolvedTab(router, 'timeline');
    expect(router.state.resolvedLocation?.search).toMatchObject({ s: stored });
  });
});
