// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useLayoutEffect } from 'react';
import { gzipSync, strToU8 } from 'fflate';
import { Provider as JotaiProvider, createStore, useAtomValue, useSetAtom } from 'jotai';
import {
  LONG_ENTITY_DENSITY_DEFAULT,
  useDebouncedZoomRange,
  useHydrateTimelineAtoms,
  useOperatorSelection,
  useSerializableViewState,
  useSetDebouncedZoomRange,
  useSetZoomRange,
  useZoomRange,
} from '@quent/hooks';
import { longEntityDensityAtom } from '@quent/hooks/testing';
import { NVTX_SECTION_ID, toast, Toaster } from '@quent/components';
import type { Operator } from '@quent/utils';
import { render, renderHook, screen, waitFor, userEvent } from '@/test/test-utils';
import { entitiesTableStateAtom, type EntitiesTableState } from '@/atoms/entitiesTable';
import {
  expandedIdsAtom,
  pinnedIdsAtom,
  pinnedPanelSizeAtom,
  resourceFilterAtom,
  rootResourceTypeAtom,
  selectedTimelineEntityIdAtom,
  selectedFsmTypesAtom,
  selectedTypesAtom,
} from '@/atoms/resourceTree';
import {
  EMPTY_RESOURCE_FILTER,
  type ResourceFilter,
} from '@/features/resource-filter/resourceFilter';
import {
  DEFAULT_OPERATOR_TABLE_ENABLED,
  OPERATOR_TABLE_INDEX_ORDER,
  OPERATOR_TABLE_PERSIST_KEY,
} from '@/components/operator-table/types';
import { CopyLinkButton } from './CopyLinkButton';
import { ViewStateBoundary } from './ViewStateBoundary';
import { UrlViewState } from './UrlViewState';
import { decodeViewState, encodeViewState } from './viewState.codec';
import { useViewState } from './viewState.context';
import { MAX_EXPANDED_RESOURCE_IDS, MAX_SELECTED_NODE_IDS } from './viewState.schema';

const BOUNDARY_PROPS = {
  engineId: 'e',
  queryId: 'q',
  activeTab: 'timeline' as const,
  initialPlanId: '',
  durationSeconds: 100,
  isQueryReady: true,
  operators: [],
};

const RESOURCE_A_ID = '01a025ff-ea8b-7881-9d31-72a275872c9d';
const RESOURCE_B_ID = '01a025ff-ea8b-7881-9d31-72a275872c9e';

function encodeRawState(value: unknown): string {
  const compressed = gzipSync(strToU8(JSON.stringify(value)), { level: 9, mtime: 0 });
  let binary = '';
  for (const byte of compressed) {
    binary += String.fromCharCode(byte);
  }
  return `v3.${btoa(binary).replace(/\+/gu, '-').replace(/\//gu, '_').replace(/=+$/u, '')}`;
}

const VIEW_STATE_OPERATORS: Operator[] = [
  {
    id: 'operator-a',
    plan_id: null,
    parent_operator_ids: [],
    instance_name: 'Operator A',
    operator_type_name: null,
    custom_attributes: [],
    statistics: null,
    active_span: null,
  },
  {
    id: 'operator-child',
    plan_id: null,
    parent_operator_ids: ['operator-a'],
    instance_name: 'Operator Child',
    operator_type_name: null,
    custom_attributes: [],
    statistics: null,
    active_span: null,
  },
];

function ViewportProbe() {
  const immediate = useZoomRange();
  const debounced = useDebouncedZoomRange();
  return <output data-testid="viewport">{JSON.stringify({ immediate, debounced })}</output>;
}

function IntakeStatusProbe() {
  const viewState = useViewState();
  return <output data-testid="intake-status">{viewState?.intakeStatus.kind}</output>;
}

function InitialEntitiesProbe() {
  const state = useAtomValue(entitiesTableStateAtom);
  return <output data-testid="initial-entities">{JSON.stringify(state)}</output>;
}

function ExpandedRowsProbe() {
  const expandedIds = useAtomValue(expandedIdsAtom);
  return <output data-testid="expanded-rows">{JSON.stringify([...expandedIds].sort())}</output>;
}

function TimelineEntityProbe() {
  const selectedEntityId = useAtomValue(selectedTimelineEntityIdAtom);
  return <output data-testid="timeline-entity">{selectedEntityId}</output>;
}

function SerializableStateProbe() {
  const { read } = useSerializableViewState({
    operatorTablePersistKey: OPERATOR_TABLE_PERSIST_KEY,
    operatorTableGroupKeys: OPERATOR_TABLE_INDEX_ORDER,
    operatorTableDefaultGroups: DEFAULT_OPERATOR_TABLE_ENABLED,
    operators: [],
  });
  const expandedIds = useAtomValue(expandedIdsAtom);
  const selectedTypes = useAtomValue(selectedTypesAtom);
  const selectedFsmTypes = useAtomValue(selectedFsmTypesAtom);
  const rootResourceType = useAtomValue(rootResourceTypeAtom);
  const resourceFilter = useAtomValue(resourceFilterAtom);
  return (
    <output data-testid="serializable-state">
      {JSON.stringify({
        view: read(null),
        resources: {
          expandedIds: [...expandedIds].sort(),
          selectedTypes: [...selectedTypes],
          selectedFsmTypes: [...selectedFsmTypes],
          rootResourceType,
          resourceFilter,
        },
      })}
    </output>
  );
}

function OperatorSelectionProbe() {
  const selection = useOperatorSelection();
  return (
    <output data-testid="operator-selection">
      {JSON.stringify(
        [...selection.selections].map(([id, value]) => ({
          id,
          label: value.label,
          operatorIds: [...value.operatorIds],
        }))
      )}
    </output>
  );
}

function SeedViewport({ start, end }: { start: number; end: number }) {
  const setImmediate = useSetZoomRange();
  const setDebounced = useSetDebouncedZoomRange();

  useLayoutEffect(() => {
    setImmediate({ start, end });
    setDebounced({ start, end });
  }, [end, setDebounced, setImmediate, start]);
  return null;
}

function SeedExpandedRows({ ids }: { ids: string[] }) {
  const setExpandedIds = useSetAtom(expandedIdsAtom);

  useLayoutEffect(() => {
    setExpandedIds(new Set(ids));
  }, [ids, setExpandedIds]);
  return null;
}

function SeedSelectedOperators({ ids }: { ids: string[] }) {
  const { hydrate } = useSerializableViewState({
    operatorTablePersistKey: OPERATOR_TABLE_PERSIST_KEY,
    operatorTableGroupKeys: OPERATOR_TABLE_INDEX_ORDER,
    operatorTableDefaultGroups: DEFAULT_OPERATOR_TABLE_ENABLED,
    operators: [],
  });

  useLayoutEffect(() => {
    hydrate({ selection: { operatorNodeIds: ids } });
  }, [hydrate, ids]);
  return null;
}

function SeedPinnedRows({ ids }: { ids: string[] }) {
  const setPinnedIds = useSetAtom(pinnedIdsAtom);

  useLayoutEffect(() => {
    setPinnedIds(new Set(ids));
  }, [ids, setPinnedIds]);
  return null;
}

function SelectTimelineEntityButton({ id }: { id: string }) {
  const setSelectedEntityId = useSetAtom(selectedTimelineEntityIdAtom);
  return (
    <button type="button" onClick={() => setSelectedEntityId(id)}>
      Select timeline entity
    </button>
  );
}

function PinnedRowsProbe() {
  const pinnedIds = useAtomValue(pinnedIdsAtom);
  return <output data-testid="pinned-rows">{JSON.stringify([...pinnedIds])}</output>;
}

function SeedEmptyDataFlowDimensions() {
  const { hydrate } = useSerializableViewState({
    operatorTablePersistKey: OPERATOR_TABLE_PERSIST_KEY,
    operatorTableGroupKeys: OPERATOR_TABLE_INDEX_ORDER,
    operatorTableDefaultGroups: DEFAULT_OPERATOR_TABLE_ENABLED,
    operators: [],
  });

  useLayoutEffect(() => {
    hydrate({ dataFlow: { dimensions: [] } });
  }, [hydrate]);
  return null;
}

function SeedResourceFilter({ filter }: { filter: ResourceFilter }) {
  const setResourceFilter = useSetAtom(resourceFilterAtom);

  useLayoutEffect(() => {
    setResourceFilter(filter);
  }, [filter, setResourceFilter]);
  return null;
}

function SeedEntitiesState({ state }: { state: EntitiesTableState }) {
  const setEntitiesState = useSetAtom(entitiesTableStateAtom);

  useLayoutEffect(() => {
    setEntitiesState(state);
  }, [setEntitiesState, state]);
  return null;
}

function HydrateTimelineDuringRender() {
  useHydrateTimelineAtoms({
    zoomRange: { start: 0, end: 100 },
    debouncedZoomRange: { start: 0, end: 100 },
    startTimeMs: 0,
  });
  return null;
}

describe('ViewStateBoundary', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('hydrates timeline viewport and expanded rows before rendering children', () => {
    const encoded = encodeViewState({
      route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
      timeline: { zoomRange: { start: 10, end: 40 }, selectedEntityId: 'entity-a' },
      resources: { expandedRowIds: [RESOURCE_B_ID, RESOURCE_A_ID] },
    });
    expect(encoded.ok).toBe(true);
    if (!encoded.ok) {
      return;
    }

    render(
      <JotaiProvider>
        <ViewStateBoundary {...BOUNDARY_PROPS} encodedState={encoded.value}>
          <ViewportProbe />
          <ExpandedRowsProbe />
          <TimelineEntityProbe />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    expect(screen.getByTestId('viewport')).toHaveTextContent(
      JSON.stringify({
        immediate: { start: 10, end: 40 },
        debounced: { start: 10, end: 40 },
      })
    );
    expect(screen.getByTestId('expanded-rows')).toHaveTextContent(
      JSON.stringify([RESOURCE_A_ID, RESOURCE_B_ID])
    );
    expect(screen.getByTestId('timeline-entity')).toHaveTextContent('entity-a');
  });

  it('removes consumed shared state from the address bar', () => {
    const encoded = encodeViewState({
      route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
      timeline: { zoomRange: { start: 10, end: 40 } },
    });
    expect(encoded.ok).toBe(true);
    if (!encoded.ok) {
      return;
    }
    window.history.replaceState(
      null,
      '',
      `/profile/engine/e/query/q/timeline?s=${encodeURIComponent(encoded.value)}&unrelated=kept#view`
    );

    render(
      <JotaiProvider>
        <ViewStateBoundary {...BOUNDARY_PROPS} encodedState={encoded.value}>
          <UrlViewState active />
          <ViewportProbe />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    expect(window.location.search).toBe('?unrelated=kept');
    expect(window.location.hash).toBe('#view');
  });

  it('hydrates a legacy v1 viewport without version-specific branching', () => {
    render(
      <JotaiProvider>
        <ViewStateBoundary
          {...BOUNDARY_PROPS}
          encodedState="v1.H4sIAAAAAAACA6tWqsrPzw1KzEtPVbKqViouSSwqUbIy0FFKzUsB0nomBua1tQAidcVYJQAAAA"
        >
          <ViewportProbe />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    expect(screen.getByTestId('viewport')).toHaveTextContent(
      JSON.stringify({
        immediate: { start: 0, end: 0.407 },
        debounced: { start: 0, end: 0.407 },
      })
    );
  });

  it('hydrates comprehensive view state before rendering children', () => {
    const encoded = encodeViewState({
      route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
      timeline: { zoomRange: { start: 10, end: 40 } },
      selection: {
        planId: 'plan-a',
        operatorNodeIds: ['operator-a', 'operator-child', 'operator-unknown'],
      },
      resources: {
        expandedRowIds: ['worker-a'],
        resourceFilter: {
          search: 'worker',
          resourceTypes: ['channel', 'memory'],
          fsmTypes: ['task', 'transfer'],
          showOthers: true,
        },
        rootResourceType: 'channel',
        resourceTypeSelections: [{ rowId: 'worker-a', resourceType: 'memory' }],
        fsmSelections: [{ rowId: 'worker-a', fsmType: 'task' }],
      },
      dag: {
        nodeColorField: 'duration_s',
        nodeColorPalette: 'viridis',
        edgeWidthField: 'bytes',
        edgeColorField: 'rows',
        edgeColorPalette: 'purple',
        nodeLabelField: 'type',
        layoutDirection: 'top-to-bottom',
        scaleType: 'linear',
      },
      dataFlow: {
        enabled: false,
        measure: 'bytes',
        labelMeasure: 'tasks',
        dimensions: ['filesystem'],
        playheadS: 25,
      },
      operatorTable: {
        groupingOrder: ['partition', 'item_type', 'item'],
        enabledGroups: ['partition', 'item_type'],
        visibleStats: ['duration_s', 'spill_bytes'],
        aggregation: 'max',
        sort: [{ id: 'spill_bytes', desc: true }],
      },
    });
    expect(encoded.ok).toBe(true);
    if (!encoded.ok) {
      return;
    }

    render(
      <JotaiProvider>
        <ViewStateBoundary
          {...BOUNDARY_PROPS}
          initialPlanId="root-plan"
          operators={VIEW_STATE_OPERATORS}
          encodedState={encoded.value}
        >
          <SerializableStateProbe />
          <OperatorSelectionProbe />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    const value = JSON.parse(screen.getByTestId('serializable-state').textContent ?? '{}');
    expect(value).toMatchObject({
      view: {
        selection: {
          planId: 'plan-a',
          operatorNodeIds: ['operator-a', 'operator-child', 'operator-unknown'],
        },
        dag: {
          nodeColorField: 'duration_s',
          nodeColorPalette: 'viridis',
          edgeWidthField: 'bytes',
          edgeColorField: 'rows',
          edgeColorPalette: 'purple',
          nodeLabelField: 'type',
          layoutDirection: 'top-to-bottom',
          scaleType: 'linear',
        },
        dataFlow: {
          enabled: false,
          measure: 'bytes',
          labelMeasure: 'tasks',
          dimensions: ['filesystem'],
          playheadS: 25,
        },
        operatorTable: {
          groupingOrder: ['partition', 'item_type', 'item'],
          enabledGroups: ['partition', 'item_type'],
          visibleStats: ['duration_s', 'spill_bytes'],
          aggregation: 'max',
          sort: [{ id: 'spill_bytes', desc: true }],
        },
      },
      resources: {
        expandedIds: ['worker-a'],
        selectedTypes: [['worker-a', 'memory']],
        selectedFsmTypes: [['worker-a', 'task']],
        rootResourceType: 'channel',
        resourceFilter: {
          search: 'worker',
          resourceTypes: ['channel', 'memory'],
          fsmTypes: ['task', 'transfer'],
          showOthers: true,
        },
      },
    });
    expect(screen.getByTestId('operator-selection')).toHaveTextContent(
      JSON.stringify([
        {
          id: 'operator-a',
          label: 'Operator A',
          operatorIds: ['operator-a', 'operator-child'],
        },
        {
          id: 'operator-unknown',
          label: 'operator-unknown',
          operatorIds: ['operator-unknown'],
        },
      ])
    );
  });

  it('migrates legacy operator detail IDs into operator filters', () => {
    const encoded = encodeRawState({
      route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
      timeline: { zoomRange: { start: 10, end: 40 } },
      selection: {
        planId: 'plan-a',
        operatorNodeIds: [],
        operatorDetailsNodeIds: ['operator-a', 'operator-child'],
      },
    });

    render(
      <JotaiProvider>
        <ViewStateBoundary
          {...BOUNDARY_PROPS}
          operators={VIEW_STATE_OPERATORS}
          encodedState={encoded}
        >
          <SerializableStateProbe />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    const value = JSON.parse(screen.getByTestId('serializable-state').textContent ?? '{}');
    expect(value.view.selection).toEqual({
      planId: 'plan-a',
      operatorNodeIds: ['operator-a', 'operator-child'],
    });
  });

  it('clears an existing resource filter when shared state omits resources', () => {
    const encoded = encodeViewState({
      route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
      timeline: { zoomRange: { start: 10, end: 40 } },
    });
    expect(encoded.ok).toBe(true);
    if (!encoded.ok) {
      return;
    }
    const store = createStore();
    store.set(resourceFilterAtom, {
      search: 'stale',
      resourceTypes: ['gpu'],
      fsmTypes: ['task'],
      showOthers: true,
    });

    render(
      <JotaiProvider store={store}>
        <ViewStateBoundary {...BOUNDARY_PROPS} encodedState={encoded.value}>
          <SerializableStateProbe />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    const value = JSON.parse(screen.getByTestId('serializable-state').textContent ?? '{}');
    expect(value.resources.resourceFilter).toEqual(EMPTY_RESOURCE_FILTER);
  });

  it('exposes v3 entity state before rendering the entities route', () => {
    const entities = {
      entityType: 'task',
      resourceId: 'resource-a',
      minUsageS: 0.5,
      window: { start: 10, end: 40 },
      sortDir: 'Asc' as const,
      pageSize: 100,
      page: 2,
      selectedEntityId: 'entity-a',
    };
    const encoded = encodeViewState({
      route: { engineId: 'e', queryId: 'q', tab: 'entities' },
      selection: { operatorNodeIds: ['operator-a'] },
      entities,
    });
    expect(encoded.ok).toBe(true);
    if (!encoded.ok) {
      return;
    }

    render(
      <JotaiProvider>
        <ViewStateBoundary {...BOUNDARY_PROPS} activeTab="entities" encodedState={encoded.value}>
          <InitialEntitiesProbe />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    expect(screen.getByTestId('initial-entities')).toHaveTextContent(
      JSON.stringify({
        filters: {
          entityType: 'task',
          resourceId: 'resource-a',
          minUsageS: '0.5',
          windowStart: '10',
          windowEnd: '40',
          sortDir: 'Asc',
          pageSize: 100,
        },
        page: 2,
        selected: null,
        selectedEntityId: 'entity-a',
      })
    );
  });

  it('does not subscribe to render-time timeline hydration', () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => undefined);

    render(
      <JotaiProvider>
        <ViewStateBoundary {...BOUNDARY_PROPS}>
          <HydrateTimelineDuringRender />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    expect(consoleError).not.toHaveBeenCalledWith(
      expect.stringContaining('Cannot update a component')
    );
  });

  it('shows an error toast for invalid incoming state without hydrating it', async () => {
    const selectedMessage = `Shared links support at most ${MAX_SELECTED_NODE_IDS} selected operators.`;
    const expandedMessage = `Shared links support at most ${MAX_EXPANDED_RESOURCE_IDS} expanded resources.`;
    const encoded = encodeRawState({
      route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
      timeline: { zoomRange: { start: 10, end: 40 } },
      selection: {
        operatorNodeIds: Array.from(
          { length: MAX_SELECTED_NODE_IDS + 1 },
          (_, index) => `operator-${index}`
        ),
      },
      resources: {
        expandedRowIds: Array.from(
          { length: MAX_EXPANDED_RESOURCE_IDS + 1 },
          (_, index) => `resource-${index}`
        ),
      },
    });
    const toastSpy = vi.spyOn(toast, 'add');
    render(
      <>
        <JotaiProvider>
          <ViewStateBoundary {...BOUNDARY_PROPS} encodedState={encoded}>
            <UrlViewState active />
            <IntakeStatusProbe />
            <ViewportProbe />
          </ViewStateBoundary>
        </JotaiProvider>
        <Toaster />
      </>
    );

    expect(screen.getByTestId('intake-status')).toHaveTextContent('error');
    expect(screen.getByTestId('viewport')).toHaveTextContent(
      JSON.stringify({
        immediate: { start: 0, end: 0 },
        debounced: { start: 0, end: 0 },
      })
    );
    await waitFor(() => expect(toastSpy).toHaveBeenCalledTimes(2));
    expect(toastSpy).toHaveBeenNthCalledWith(
      1,
      expect.objectContaining({
        id: 'view-state-intake-0',
        type: 'error',
        title: 'Could not restore shared view',
        description: expect.stringContaining(selectedMessage),
      })
    );
    expect(toastSpy).toHaveBeenNthCalledWith(
      2,
      expect.objectContaining({
        id: 'view-state-intake-1',
        type: 'error',
        title: 'Could not restore shared view',
        description: expect.stringContaining(expandedMessage),
      })
    );
    await waitFor(() =>
      expect(document.querySelector('[data-slot="toast-title"]')).toHaveTextContent(
        'Could not restore shared view'
      )
    );
  });

  it('groups more than three incoming errors in an expandable summary toast', async () => {
    const encoded = encodeRawState({
      route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
      timeline: { zoomRange: { start: -1, end: 0 } },
      selection: { planId: 'p'.repeat(129) },
      resources: {
        expandedRowIds: Array.from(
          { length: MAX_EXPANDED_RESOURCE_IDS + 1 },
          (_, index) => `resource-${index}`
        ),
      },
    });
    const toastSpy = vi.spyOn(toast, 'add');

    render(
      <>
        <JotaiProvider>
          <ViewStateBoundary {...BOUNDARY_PROPS} encodedState={encoded}>
            <UrlViewState active />
            <IntakeStatusProbe />
          </ViewStateBoundary>
        </JotaiProvider>
        <Toaster />
      </>
    );

    await waitFor(() => expect(toastSpy).toHaveBeenCalledTimes(1));
    expect(toastSpy).toHaveBeenCalledWith(
      expect.objectContaining({
        id: 'view-state-intake-summary',
        type: 'error',
        title: 'Could not restore shared view',
        description: null,
      })
    );

    const expand = await screen.findByText('4 errors, click to expand', { selector: 'button' });
    expect(expand).toHaveAttribute('aria-expanded', 'false');
    await userEvent.click(expand);
    const collapse = await screen.findByText('Hide details', { selector: 'button' });
    expect(collapse).toHaveAttribute('aria-expanded', 'true');
    expect(
      screen.getAllByText('Too small: expected number to be >=0 (timeline.zoomRange.start)')[0]
    ).toBeVisible();
  });

  it('copies the current viewport without changing the address bar', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText },
    });
    window.history.replaceState(null, '', '/profile/engine/e/query/q/timeline?unrelated=kept');

    render(
      <>
        <JotaiProvider>
          <ViewStateBoundary {...BOUNDARY_PROPS}>
            <SeedViewport start={20} end={60} />
            <SelectTimelineEntityButton id="entity-a" />
            <SeedExpandedRows ids={[RESOURCE_B_ID, NVTX_SECTION_ID, RESOURCE_A_ID]} />
            <SeedEmptyDataFlowDimensions />
            <SeedResourceFilter
              filter={{
                search: 'resource',
                resourceTypes: ['channel'],
                fsmTypes: [],
                showOthers: false,
              }}
            />
            <ViewportProbe />
            <CopyLinkButton />
          </ViewStateBoundary>
        </JotaiProvider>
      </>
    );

    await waitFor(() => expect(screen.getByTestId('viewport')).toHaveTextContent('"start":20'));
    await userEvent.click(screen.getByRole('button', { name: 'Select timeline entity' }));
    const originalUrl = window.location.href;
    await userEvent.click(screen.getByRole('button', { name: 'Copy Link' }));

    await waitFor(() => expect(writeText).toHaveBeenCalledOnce());
    expect(screen.getByRole('button', { name: 'Copy Link' }).querySelector('svg')).toHaveClass(
      'lucide-check'
    );
    const copiedUrl = writeText.mock.calls[0][0] as string;
    const parsedUrl = new URL(copiedUrl);
    const encoded = parsedUrl.searchParams.get('s');
    expect(encoded).not.toBeNull();
    expect(parsedUrl.searchParams.has('unrelated')).toBe(false);
    expect(decodeViewState(encoded!)).toEqual({
      ok: true,
      value: {
        version: 'v3',
        data: {
          route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
          timeline: { zoomRange: { start: 20, end: 60 }, selectedEntityId: 'entity-a' },
          resources: {
            expandedRowIds: [RESOURCE_A_ID, RESOURCE_B_ID, NVTX_SECTION_ID],
            resourceFilter: { search: 'resource', resourceTypes: ['channel'] },
          },
        },
      },
    });
    expect(window.location.href).toBe(originalUrl);
  });

  it('keeps the hash route when copying a link under hash history', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText },
    });
    window.history.replaceState(null, '', '/simulator/#/profile/engine/e/query/q/timeline');

    render(
      <JotaiProvider>
        <ViewStateBoundary {...BOUNDARY_PROPS}>
          <CopyLinkButton />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    await userEvent.click(await screen.findByRole('button', { name: 'Copy Link' }));
    await waitFor(() => expect(writeText).toHaveBeenCalledOnce());

    const copiedUrl = new URL(writeText.mock.calls[0][0] as string);
    expect(copiedUrl.pathname).toBe('/simulator/');
    expect(copiedUrl.search).toBe('');
    expect(copiedUrl.hash).toMatch(/^#\/profile\/engine\/e\/query\/q\/timeline\?s=v3\./);
    window.history.replaceState(null, '', '/');
  });

  it('removes a restored state from the hash route', () => {
    const encoded = encodeViewState({
      route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
      timeline: { zoomRange: { start: 10, end: 40 } },
    });
    expect(encoded.ok).toBe(true);
    if (!encoded.ok) {
      return;
    }
    window.history.replaceState(
      null,
      '',
      `/simulator/#/profile/engine/e/query/q/timeline?s=${encodeURIComponent(encoded.value)}`
    );

    render(
      <JotaiProvider>
        <ViewStateBoundary {...BOUNDARY_PROPS} encodedState={encoded.value}>
          <UrlViewState active />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    expect(window.location.hash).toBe('#/profile/engine/e/query/q/timeline');
    window.history.replaceState(null, '', '/');
  });

  it('includes Show All when copying an active resource filter', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText },
    });

    render(
      <>
        <JotaiProvider>
          <ViewStateBoundary {...BOUNDARY_PROPS}>
            <SeedViewport start={20} end={60} />
            <SeedResourceFilter
              filter={{
                search: 'resource',
                resourceTypes: [],
                fsmTypes: [],
                showOthers: true,
              }}
            />
            <CopyLinkButton />
          </ViewStateBoundary>
        </JotaiProvider>
      </>
    );

    await userEvent.click(await screen.findByRole('button', { name: 'Copy Link' }));
    await waitFor(() => expect(writeText).toHaveBeenCalledOnce());

    const copiedUrl = new URL(writeText.mock.calls[0][0] as string);
    const encoded = copiedUrl.searchParams.get('s');
    expect(encoded).not.toBeNull();
    expect(decodeViewState(encoded!)).toMatchObject({
      ok: true,
      value: {
        version: 'v3',
        data: {
          resources: {
            resourceFilter: { search: 'resource', showOthers: true },
          },
        },
      },
    });
  });

  it('copies entity filters without requiring timeline state', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText },
    });
    window.history.replaceState(null, '', '/profile/engine/e/query/q/entities');
    const entities = {
      entityType: 'task',
      minUsageS: 0.5,
      window: { start: 10, end: 40 },
      sortDir: 'Asc' as const,
      page: 3,
      selectedEntityId: 'entity-a',
    };
    const tableState: EntitiesTableState = {
      filters: {
        entityType: 'task',
        resourceId: null,
        minUsageS: '0.5',
        windowStart: '10',
        windowEnd: '40',
        sortDir: 'Asc',
        pageSize: 50,
      },
      page: 3,
      selected: null,
      selectedEntityId: 'entity-a',
    };

    render(
      <>
        <JotaiProvider>
          <ViewStateBoundary {...BOUNDARY_PROPS} activeTab="entities">
            <SeedEntitiesState state={tableState} />
            <CopyLinkButton />
          </ViewStateBoundary>
        </JotaiProvider>
      </>
    );

    await userEvent.click(screen.getByRole('button', { name: 'Copy Link' }));
    await waitFor(() => expect(writeText).toHaveBeenCalledOnce());
    const encoded = new URL(writeText.mock.calls[0][0] as string).searchParams.get('s');

    expect(decodeViewState(encoded!)).toEqual({
      ok: true,
      value: {
        version: 'v3',
        data: {
          route: { engineId: 'e', queryId: 'q', tab: 'entities' },
          entities,
        },
      },
    });
  });

  it('refuses to copy entity filters when a blank window end falls before the start', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText },
    });
    const toastSpy = vi.spyOn(toast, 'add');
    const tableState: EntitiesTableState = {
      filters: {
        entityType: null,
        resourceId: null,
        minUsageS: '',
        windowStart: String(BOUNDARY_PROPS.durationSeconds + 1),
        windowEnd: '',
        sortDir: 'Desc',
        pageSize: 50,
      },
      page: 0,
      selected: null,
      selectedEntityId: null,
    };

    render(
      <JotaiProvider>
        <ViewStateBoundary {...BOUNDARY_PROPS} activeTab="entities">
          <SeedEntitiesState state={tableState} />
          <CopyLinkButton />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    await userEvent.click(screen.getByRole('button', { name: 'Copy Link' }));

    expect(toastSpy).toHaveBeenCalledWith(
      expect.objectContaining({
        type: 'error',
        description: 'Fix the entity filters before capturing view state.',
      })
    );
    expect(writeText).not.toHaveBeenCalled();
  });

  it('shows an error toast when copying fails', async () => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: vi.fn().mockRejectedValue(new Error('denied')) },
    });
    const toastSpy = vi.spyOn(toast, 'add');

    render(
      <>
        <JotaiProvider>
          <ViewStateBoundary {...BOUNDARY_PROPS}>
            <SeedViewport start={20} end={60} />
            <CopyLinkButton />
          </ViewStateBoundary>
        </JotaiProvider>
      </>
    );

    await userEvent.click(await screen.findByRole('button', { name: 'Copy Link' }));
    await waitFor(() =>
      expect(toastSpy).toHaveBeenCalledWith(
        expect.objectContaining({
          id: 'view-state-copy-error-0',
          type: 'error',
          title: 'Could not copy link',
        })
      )
    );
  });

  it('shows each generation error in a separate toast', async () => {
    const selectedMessage = `Shared links support at most ${MAX_SELECTED_NODE_IDS} selected operators.`;
    const expandedMessage = `Shared links support at most ${MAX_EXPANDED_RESOURCE_IDS} expanded resources.`;
    const selectedIds = Array.from(
      { length: MAX_SELECTED_NODE_IDS + 1 },
      (_, index) => `operator-${index}`
    );
    const expandedIds = Array.from(
      { length: MAX_EXPANDED_RESOURCE_IDS + 1 },
      (_, index) => `resource-${index}`
    );
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText },
    });
    const toastSpy = vi.spyOn(toast, 'add');

    render(
      <>
        <JotaiProvider>
          <ViewStateBoundary {...BOUNDARY_PROPS}>
            <SeedViewport start={20} end={60} />
            <SeedSelectedOperators ids={selectedIds} />
            <SeedExpandedRows ids={expandedIds} />
            <CopyLinkButton />
          </ViewStateBoundary>
        </JotaiProvider>
        <Toaster />
      </>
    );

    await userEvent.click(await screen.findByRole('button', { name: 'Copy Link' }));

    await waitFor(() => expect(toastSpy).toHaveBeenCalledTimes(2));
    expect(toastSpy).toHaveBeenNthCalledWith(
      1,
      expect.objectContaining({
        id: 'view-state-copy-error-0',
        type: 'error',
        title: 'Could not copy link',
        description: expect.stringContaining(selectedMessage),
      })
    );
    expect(toastSpy).toHaveBeenNthCalledWith(
      2,
      expect.objectContaining({
        id: 'view-state-copy-error-1',
        type: 'error',
        title: 'Could not copy link',
        description: expect.stringContaining(expandedMessage),
      })
    );
    expect(writeText).not.toHaveBeenCalled();
  });
});

describe('ViewStateBoundary pinned rows', () => {
  const LANE_ID = `__long_entities__${RESOURCE_A_ID}`;

  afterEach(() => {
    vi.restoreAllMocks();
  });

  function encodeState(resources?: { pinnedRowIds: string[] }) {
    const encoded = encodeViewState({
      route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
      timeline: { zoomRange: { start: 10, end: 40 } },
      ...(resources ? { resources } : {}),
    });
    if (!encoded.ok) {
      throw new Error('Failed to encode the test link');
    }
    return encoded.value;
  }

  function mockClipboard() {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } });
    return writeText;
  }

  it('restores pinned rows from a shared link', () => {
    render(
      <JotaiProvider>
        <ViewStateBoundary
          {...BOUNDARY_PROPS}
          encodedState={encodeState({ pinnedRowIds: [RESOURCE_B_ID, LANE_ID] })}
        >
          <PinnedRowsProbe />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    expect(screen.getByTestId('pinned-rows')).toHaveTextContent(
      JSON.stringify([RESOURCE_B_ID, LANE_ID])
    );
  });

  it('replaces pins already in the session with the ones in the link', () => {
    const store = createStore();
    store.set(pinnedIdsAtom, new Set([RESOURCE_A_ID]));
    expect([...store.get(pinnedIdsAtom)]).toEqual([RESOURCE_A_ID]);

    render(
      <JotaiProvider store={store}>
        <ViewStateBoundary {...BOUNDARY_PROPS} encodedState={encodeState()}>
          <PinnedRowsProbe />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    expect(screen.getByTestId('pinned-rows')).toHaveTextContent('[]');
  });

  it('copies pinned rows into the shared link', async () => {
    const writeText = mockClipboard();

    render(
      <JotaiProvider>
        <ViewStateBoundary {...BOUNDARY_PROPS}>
          <SeedViewport start={20} end={60} />
          <SeedPinnedRows ids={[RESOURCE_B_ID, RESOURCE_A_ID]} />
          <CopyLinkButton />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    await userEvent.click(await screen.findByRole('button', { name: 'Copy Link' }));
    await waitFor(() => expect(writeText).toHaveBeenCalledOnce());

    const encoded = new URL(writeText.mock.calls[0][0] as string).searchParams.get('s');
    expect(decodeViewState(encoded!)).toMatchObject({
      ok: true,
      value: { data: { resources: { pinnedRowIds: [RESOURCE_B_ID, RESOURCE_A_ID] } } },
    });
  });

  it('leaves pins out of the link when nothing is pinned', async () => {
    const writeText = mockClipboard();

    render(
      <JotaiProvider>
        <ViewStateBoundary {...BOUNDARY_PROPS}>
          <SeedViewport start={20} end={60} />
          <CopyLinkButton />
        </ViewStateBoundary>
      </JotaiProvider>
    );

    await userEvent.click(await screen.findByRole('button', { name: 'Copy Link' }));
    await waitFor(() => expect(writeText).toHaveBeenCalledOnce());

    const encoded = new URL(writeText.mock.calls[0][0] as string).searchParams.get('s');
    const decoded = decodeViewState(encoded!);
    expect(decoded.ok && 'resources' in decoded.value.data).toBe(false);
  });
});

describe('ViewStateBoundary restored state', () => {
  it.each([
    { playheadS: 10, enabledGroups: ['partition', 'item_type', 'item'] as const },
    { playheadS: 0, enabledGroups: [] as const },
  ])('recaptures the restored state with playhead $playheadS', ({ playheadS, enabledGroups }) => {
    const encoded = encodeViewState({
      route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
      timeline: { zoomRange: { start: 10, end: 20 } },
      dag: { nodeColorPalette: 'blue' },
      dataFlow: { enabled: true, playheadS },
      operatorTable: { enabledGroups: [...enabledGroups], visibleStats: [], sort: [] },
    });
    if (!encoded.ok) {
      throw new Error('fixture failed to encode');
    }
    const store = createStore();
    store.set(longEntityDensityAtom, 5);
    const { result } = renderHook(useViewState, {
      wrapper: ({ children }) => (
        <JotaiProvider store={store}>
          <ViewStateBoundary {...BOUNDARY_PROPS} encodedState={encoded.value}>
            {children}
          </ViewStateBoundary>
        </JotaiProvider>
      ),
    });

    expect(store.get(longEntityDensityAtom)).toBe(LONG_ENTITY_DENSITY_DEFAULT);
    const captured = result.current?.captureEncodedState();
    expect(captured?.ok && decodeViewState(captured.value)).toEqual({
      ok: true,
      value: {
        version: 'v3',
        data: {
          route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
          timeline: { zoomRange: { start: 10, end: 20 } },
          ...(playheadS === 0 && { dataFlow: { playheadS: 0 } }),
          operatorTable: {
            ...(enabledGroups.length === 0 && { enabledGroups: [] }),
            visibleStats: [],
            sort: [],
          },
        },
      },
    });
  });

  function encodeState(): string {
    const encoded = encodeViewState({
      route: { engineId: 'e', queryId: 'q', tab: 'timeline' },
      timeline: { zoomRange: { start: 10, end: 20 }, longEntityDensity: 2 },
      resources: { pinnedRowsPanelSize: 240 },
    });
    if (!encoded.ok) {
      throw new Error('fixture failed to encode');
    }
    return encoded.value;
  }

  it('keeps later edits when the operators or duration change', () => {
    const encodedState = encodeState();
    const store = createStore();
    const renderBoundary = (props: { operators: never[]; durationSeconds: number }) => (
      <JotaiProvider store={store}>
        <ViewStateBoundary {...BOUNDARY_PROPS} {...props} encodedState={encodedState}>
          <div>content</div>
        </ViewStateBoundary>
      </JotaiProvider>
    );

    const view = render(renderBoundary({ operators: [], durationSeconds: 100 }));
    expect(store.get(pinnedPanelSizeAtom)).toBe(240);
    expect(store.get(longEntityDensityAtom)).toBe(2);

    store.set(pinnedPanelSizeAtom, 111);
    store.set(longEntityDensityAtom, 5);
    view.rerender(renderBoundary({ operators: [], durationSeconds: 120 }));

    expect(store.get(pinnedPanelSizeAtom)).toBe(111);
    expect(store.get(longEntityDensityAtom)).toBe(5);
  });
});
