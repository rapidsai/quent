// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useLayoutEffect } from 'react';
import { act, render, screen, waitFor } from '@testing-library/react';
import { Provider as JotaiProvider, createStore } from 'jotai';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useHoveredStat, useSetSelectedPlanId, useStatGroupTableControls } from '@quent/hooks';
import type { EntityRef, QueryBundle } from '@quent/utils/query-engine';
import { ThemeProvider } from '@/contexts/ThemeContext';
import { PerspectiveOperatorTable } from './PerspectiveOperatorTable';
import {
  DEFAULT_OPERATOR_TABLE_ENABLED,
  OPERATOR_TABLE_INDEX_ORDER,
  OPERATOR_TABLE_PERSIST_KEY,
  type OperatorTableIndexKey,
} from './types';

const perspectiveMocks = vi.hoisted(() => {
  const viewDelete = vi.fn().mockResolvedValue(undefined);
  const viewSetDepth = vi.fn().mockResolvedValue(undefined);
  const viewToColumns = vi.fn().mockResolvedValue({
    __ROW_PATH__: [[], ['plan-1'], ['plan-1', 'Scan']],
    'Operator ID': ['op-1', 'op-2'],
    'Duration (s)': [1.2, 0.8],
    rows: [100, 200],
  });
  const tableView = vi.fn().mockImplementation(async () => ({
    set_depth: viewSetDepth,
    to_columns: viewToColumns,
    delete: viewDelete,
  }));
  const tableSchema = vi.fn().mockResolvedValue({
    Plan: 'string',
    Worker: 'string',
    'Plan ID': 'string',
    'Operator ID': 'string',
    'Logical Operator Type': 'string',
    'Logical Operator Instance': 'string',
    'Physical Operator Type': 'string',
    'Physical Operator Instance': 'string',
    'Attribute: format': 'string',
    'Duration (s)': 'float',
    rows: 'integer',
  });
  const tableDelete = vi.fn().mockResolvedValue(undefined);
  const clientTable = vi.fn().mockImplementation(async () => ({
    schema: tableSchema,
    view: tableView,
    delete: tableDelete,
  }));
  const clientTerminate = vi.fn().mockResolvedValue(undefined);
  const worker = vi.fn().mockImplementation(async () => ({
    table: clientTable,
    terminate: clientTerminate,
  }));
  const viewerInit = vi.fn().mockResolvedValue(undefined);
  const useOperatorTable = vi.fn();

  const viewerLoad = vi.fn().mockResolvedValue(undefined);
  const viewerRestore = vi.fn().mockResolvedValue(undefined);
  const viewerDelete = vi.fn().mockResolvedValue(undefined);
  const viewerResize = vi.fn().mockResolvedValue(undefined);
  const viewerSave = vi.fn().mockResolvedValue({ sort: [] });

  return {
    viewDelete,
    viewSetDepth,
    viewToColumns,
    tableView,
    tableSchema,
    tableDelete,
    clientTable,
    clientTerminate,
    worker,
    viewerInit,
    useOperatorTable,
    viewerLoad,
    viewerRestore,
    viewerDelete,
    viewerResize,
    viewerSave,
  };
});

vi.mock('@perspective-dev/client', () => ({
  default: {
    worker: perspectiveMocks.worker,
  },
}));

vi.mock('@perspective-dev/viewer', () => ({
  default: {
    init: perspectiveMocks.viewerInit,
  },
}));

vi.mock('@perspective-dev/viewer-datagrid', () => ({}));
vi.mock('@perspective-dev/viewer/dist/css/themes.css', () => ({}));
vi.mock('@perspective-dev/server/dist/wasm/perspective-server.wasm?url', () => ({
  default: '/mock-server.wasm',
}));
vi.mock('@perspective-dev/viewer/dist/wasm/perspective-viewer.wasm?url', () => ({
  default: '/mock-viewer.wasm',
}));

vi.mock('@quent/client', async importOriginal => {
  const actual = await importOriginal<typeof import('@quent/client')>();
  return {
    ...actual,
    useOperatorTable: (...args: unknown[]) => perspectiveMocks.useOperatorTable(...args),
  };
});

class MockPerspectiveViewerElement extends HTMLElement {
  pluginElement: HTMLDivElement;
  regularTable: HTMLTableElement;

  constructor() {
    super();
    this.pluginElement = document.createElement('div');
    this.regularTable = document.createElement('table');
    Object.assign(this.regularTable, {
      getMeta: () => undefined,
      addStyleListener: () => () => {},
      resetAutoSize: vi.fn(),
      draw: vi.fn().mockResolvedValue(undefined),
    });
    Object.assign(this.pluginElement, {
      regular_table: this.regularTable,
    });
  }

  load = perspectiveMocks.viewerLoad;
  restore = perspectiveMocks.viewerRestore;
  delete = perspectiveMocks.viewerDelete;
  resize = perspectiveMocks.viewerResize;
  save = perspectiveMocks.viewerSave;
  getPlugin = () => this.pluginElement;
}

if (!customElements.get('perspective-viewer')) {
  customElements.define('perspective-viewer', MockPerspectiveViewerElement);
}

function makeQueryBundle(): QueryBundle<EntityRef> {
  return {
    entities: {
      engine: {
        id: 'engine-1',
        start_time_unix_ns: null,
        duration_s: null,
        instance_name: null,
        implementation: null,
        custom_attributes: [],
      },
      query: {
        id: 'query-1',
        instance_name: null,
        custom_attributes: [],
        start_unix_ns: null,
        planning_s: null,
        executing_s: null,
        completed_s: null,
      },
      plans: {
        'plan-1': {
          id: 'plan-1',
          instance_name: 'Plan 1',
          parent: null,
          worker_id: 'worker-1',
          edges: [],
        },
      },
      operators: {
        'op-1': {
          id: 'op-1',
          plan_id: 'plan-1',
          parent_operator_ids: [],
          instance_name: 'Scan 1',
          operator_type_name: 'Scan',
          custom_attributes: [],
          active_span: { start: 0, end: 1.2 },
          statistics: {
            custom_statistics: [{ value: { key: 'rows', value: 100 }, quantity: null }],
          },
        },
        'op-2': {
          id: 'op-2',
          plan_id: 'plan-1',
          parent_operator_ids: [],
          instance_name: 'Scan 2',
          operator_type_name: 'Scan',
          custom_attributes: [],
          active_span: { start: 0, end: 0.8 },
          statistics: {
            custom_statistics: [{ value: { key: 'rows', value: 200 }, quantity: null }],
          },
        },
      },
      workers: {
        'worker-1': {
          id: 'worker-1',
          parent_engine_id: 'engine-1',
          instance_name: 'Worker 1',
          start_unix_ns: null,
          end_unix_ns: null,
        },
      },
      ports: {},
      resources: {},
      resource_groups: {},
      resource_types: {},
      resource_group_types: {},
      fsm_types: {},
    },
    quantity_specs: {},
  } as unknown as QueryBundle<EntityRef>;
}

function PlanSelectorHelper({ planId }: { planId: string }) {
  const setSelectedPlanId = useSetSelectedPlanId();
  return (
    <button type="button" onClick={() => setSelectedPlanId(planId)}>
      select-plan
    </button>
  );
}

function HoveredStatProbe() {
  const [hoveredStat] = useHoveredStat();
  return <output data-testid="hovered-stat">{hoveredStat?.name ?? 'none'}</output>;
}

function PersistedControlsHydrator({ seedOnMount }: { seedOnMount?: boolean }) {
  const controls = useStatGroupTableControls<OperatorTableIndexKey>({
    baseIndexOrder: [...OPERATOR_TABLE_INDEX_ORDER],
    defaultEnabled: DEFAULT_OPERATOR_TABLE_ENABLED,
    allStatNames: [],
    persistKey: OPERATOR_TABLE_PERSIST_KEY,
  });

  useLayoutEffect(() => {
    if (!seedOnMount) {
      return;
    }
    controls.handleSetIndexOrder([
      'Physical Operator Instance',
      'Plan',
      'Worker',
      'Logical Operator Type',
      'Logical Operator Instance',
      'Physical Operator Type',
    ]);
    controls.handleSetEnabledIndices(['Physical Operator Instance']);
    controls.handleSetStatOrder(['rows', 'Duration (s)']);
    controls.handleToggleStat('rows');
    controls.setAggMode('stdev');
    controls.setSorting([{ id: 'rows', desc: true }]);
  }, [seedOnMount]); // eslint-disable-line react-hooks/exhaustive-deps

  return <output data-testid="sorting-probe">{JSON.stringify(controls.sorting)}</output>;
}

describe('PerspectiveOperatorTable', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.matchMedia = vi.fn().mockImplementation(query => ({
      matches: false,
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    }));
    perspectiveMocks.useOperatorTable.mockReturnValue({
      data: new Uint8Array([1, 2, 3, 4]),
      isLoading: false,
      error: null,
    });
  });

  it('initializes the viewer when selectedPlanId populates after Arrow data has already loaded, and cleans up on unmount', async () => {
    const store = createStore();
    const bundle = makeQueryBundle();

    const { unmount } = render(
      <ThemeProvider>
        <JotaiProvider store={store}>
          <PlanSelectorHelper planId="plan-1" />
          <HoveredStatProbe />
          <PerspectiveOperatorTable engineId="engine-1" queryId="query-1" queryBundle={bundle} />
        </JotaiProvider>
      </ThemeProvider>
    );

    expect(screen.getByText('Select a plan on the left to view operators')).toBeInTheDocument();
    expect(perspectiveMocks.viewerLoad).not.toHaveBeenCalled();

    act(() => {
      screen.getByText('select-plan').click();
    });

    await waitFor(() => {
      expect(screen.getByText('Table Settings')).toBeInTheDocument();
    });

    expect(perspectiveMocks.viewerLoad).toHaveBeenCalledOnce();
    expect(perspectiveMocks.viewerRestore).toHaveBeenCalledOnce();
    expect(perspectiveMocks.tableView).toHaveBeenCalledTimes(2);
    expect(perspectiveMocks.viewDelete).toHaveBeenCalledTimes(2);

    unmount();

    await waitFor(() => {
      expect(perspectiveMocks.viewerDelete).toHaveBeenCalledOnce();
      expect(perspectiveMocks.tableDelete).toHaveBeenCalledWith({ lazy: true });
      expect(perspectiveMocks.clientTerminate).toHaveBeenCalledOnce();
    });
  });

  it('restores hydrated persisted state directly on initial load and falls back from stdev when not aggregating', async () => {
    const store = createStore();
    const bundle = makeQueryBundle();

    render(
      <ThemeProvider>
        <JotaiProvider store={store}>
          <PersistedControlsHydrator seedOnMount />
          <PlanSelectorHelper planId="plan-1" />
          <PerspectiveOperatorTable engineId="engine-1" queryId="query-1" queryBundle={bundle} />
        </JotaiProvider>
      </ThemeProvider>
    );

    act(() => {
      screen.getByText('select-plan').click();
    });

    await waitFor(() => {
      expect(screen.getByText('Table Settings')).toBeInTheDocument();
    });

    // Restores once with hydrated state, using 'sum' instead of 'stddev' since Physical Operator Instance uniquely identifies each row.
    expect(perspectiveMocks.viewerRestore).toHaveBeenCalledOnce();
    expect(perspectiveMocks.viewerRestore).toHaveBeenCalledWith(
      expect.objectContaining({
        group_by: ['Physical Operator Instance'],
        columns: ['rows'],
        aggregates: { rows: 'sum' },
        sort: [['rows', 'desc']],
      })
    );
  });

  it('syncs viewer-originated sort updates without echoing viewer.restore or re-querying WASM views', async () => {
    const store = createStore();
    const bundle = makeQueryBundle();

    render(
      <ThemeProvider>
        <JotaiProvider store={store}>
          <PersistedControlsHydrator />
          <PlanSelectorHelper planId="plan-1" />
          <PerspectiveOperatorTable engineId="engine-1" queryId="query-1" queryBundle={bundle} />
        </JotaiProvider>
      </ThemeProvider>
    );

    act(() => {
      screen.getByText('select-plan').click();
    });

    await waitFor(() => {
      expect(screen.getByText('Table Settings')).toBeInTheDocument();
    });

    perspectiveMocks.viewerRestore.mockClear();
    perspectiveMocks.tableView.mockClear();
    perspectiveMocks.viewerSave.mockResolvedValueOnce({ sort: [['Duration (s)', 'asc']] });

    const viewer = screen.getByLabelText('Operator pivot table');
    await act(async () => {
      viewer.dispatchEvent(new Event('perspective-config-update'));
    });

    await waitFor(() => {
      expect(screen.getByTestId('sorting-probe')).toHaveTextContent(
        JSON.stringify([{ id: 'Duration (s)', desc: false }])
      );
    });

    expect(perspectiveMocks.viewerRestore).not.toHaveBeenCalled();
    expect(perspectiveMocks.tableView).not.toHaveBeenCalled();
  });
});
