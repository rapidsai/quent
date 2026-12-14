// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { queryBundleQueryOptions } from '@quent/client';
import type { EntityRef, QueryBundle } from '@quent/utils';
import { expect, it, vi } from 'vite-plus/test';
import { useQuerySchema } from '@/contexts/QuerySchemaContext';
import { queryClient } from '@/lib/queryClient';
import { renderWithRouter, screen, waitFor } from '@/test/test-utils';

const { openSchema } = vi.hoisted(() => ({ openSchema: vi.fn() }));

vi.mock('@quent/schema', () => ({ openSchema }));
vi.mock('@/components/NavBarNavigator', () => ({ NavBarNavigator: () => null }));
vi.mock('@/components/QueryPlan', () => ({
  QueryPlan() {
    const { error } = useQuerySchema();
    return <div>{error ?? 'Schema pending'}</div>;
  },
}));
vi.mock('@/components/operator-table/OperatorTable', () => ({
  OperatorTable({ queryBundle }: { queryBundle: QueryBundle<EntityRef> }) {
    return <div>{queryBundle.entities.operators.scan?.instance_name}</div>;
  },
}));

it('renders the Operators tab before schema inspection settles and keeps it after a WASM failure', async () => {
  const ids = { engineId: 'schema-test-engine', queryId: 'schema-test-query' };
  const { queryKey } = queryBundleQueryOptions(ids);
  let rejectSchema!: (error: Error) => void;
  openSchema.mockReturnValueOnce(
    new Promise<never>((_, reject) => {
      rejectSchema = reject;
    })
  );
  const bundle: QueryBundle<EntityRef> = {
    query_id: ids.queryId,
    schema: {},
    duration_s: 10,
    start_time_unix_ns: 0n,
    quantity_specs: {},
    plan_tree: { id: 'plan-1', worker: null, children: [] },
    resource_tree: { Resource: { Resource: 'gpu' } },
    unique_operator_names: ['Scan'],
    entities: {
      engine: {
        id: ids.engineId,
        start_time_unix_ns: null,
        duration_s: null,
        instance_name: null,
        custom_attributes: [],
        implementation: null,
      },
      query: {
        id: ids.queryId,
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
      operators: {
        scan: {
          id: 'scan',
          plan_id: null,
          parent_operator_ids: [],
          instance_name: 'Table Scan',
          operator_type_name: 'Scan',
          custom_attributes: [],
          statistics: null,
          active_span: null,
        },
      },
      resource_types: {},
      resource_group_types: {},
      resources: {
        gpu: { id: 'gpu', instance_name: 'GPU', type_name: 'GPU', parent_group_id: '' },
      },
      resource_groups: {},
      recorded_fsm_paths: [],
    },
  };
  queryClient.setQueryData(queryKey, bundle);
  const view = renderWithRouter({
    initialPath: `/profile/engine/${ids.engineId}/query/${ids.queryId}/operators`,
  });
  try {
    await waitFor(() => {
      expect(screen.getByText('Table Scan')).toBeInTheDocument();
      expect(screen.getByText('Schema pending')).toBeInTheDocument();
      expect(openSchema).toHaveBeenCalledOnce();
    });

    rejectSchema(new Error('WASM unavailable'));
    await waitFor(() => {
      expect(screen.getByText('Error: WASM unavailable')).toBeInTheDocument();
      expect(screen.getByText('Table Scan')).toBeInTheDocument();
    });
  } finally {
    view.unmount();
    queryClient.removeQueries({ queryKey });
  }
});
