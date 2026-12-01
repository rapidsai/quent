// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from 'react';
import { createPortal } from 'react-dom';
import type { Client, Table } from '@perspective-dev/client';
import type { HTMLPerspectiveViewerElement } from '@perspective-dev/viewer';
import '@perspective-dev/viewer/dist/css/themes.css';
import serverWasmUrl from '@perspective-dev/server/dist/wasm/perspective-server.wasm?url';
import viewerWasmUrl from '@perspective-dev/viewer/dist/wasm/perspective-viewer.wasm?url';
import { useOperatorTable } from '@quent/client';
import { Button, formatStatValue, OptionMultiSelect, SelectField } from '@quent/components';
import {
  COLOR_REGISTRY_KEYS,
  useColorResolver,
  useNodeColorPalette,
  useSelectedPlanId,
  useSelectedScaleType,
  useSetHoveredStat,
  useStatGroupTableControls,
  type HoveredStatInfo,
} from '@quent/hooks';
import { AGG_MODES, computeScaleRange, type AggMode, type ScaleRange } from '@quent/utils';
import type { EntityRef, QueryBundle } from '@quent/utils/query-engine';
import { RotateCcw, Settings2 } from 'lucide-react';
import { useTabActionSlots } from '@/components/TabActionSlots';
import { THEME_DARK, useTheme } from '@/contexts/ThemeContext';
import {
  computePerspectiveLeafRanges,
  installPerspectiveCellStyles,
  type PerspectiveCellStyleHandle,
} from './perspectiveCellStyles';
import {
  buildPerspectiveAggregates,
  buildPerspectiveColumnConfig,
  buildPerspectiveControls,
  buildPerspectiveRowFilter,
  buildPerspectiveSort,
  displayPerspectiveColumnName,
  isOperatorTableIndexKey,
  parsePerspectiveSort,
  reorderPerspectiveColumns,
  resolvePerspectiveColumns,
  resolvePerspectiveGroupBy,
  type PerspectiveControls,
  type PerspectiveSort,
} from './perspectiveControls';
import {
  DEFAULT_OPERATOR_TABLE_ENABLED,
  OPERATOR_TABLE_INDEX_ORDER,
  OPERATOR_TABLE_PERSIST_KEY,
  type OperatorNumericFormat,
  type OperatorTableGroupRow,
  type OperatorTableIndexKey,
} from './types';
import {
  areOperatorRowsAggregating,
  buildOperatorGroupRows,
  buildOperatorNumericFormats,
  getOperatorTableGroupId,
} from './utils';

const PANEL_CHROME_STYLE_ID = 'quent-perspective-panel-chrome';
const PERSPECTIVE_THEME_PROPERTIES = {
  '--psp--background-color': 'hsl(var(--background))',
  '--psp--color': 'hsl(var(--foreground))',
  '--psp-inactive--color': 'hsl(var(--muted-foreground))',
  '--psp-inactive--border-color': 'hsl(var(--border))',
  '--psp-active--color': 'hsl(var(--primary))',
  '--psp-placeholder--background': 'hsl(var(--muted) / 0.45)',
  '--psp-box-shadow--color': 'hsl(var(--foreground) / 0.12)',
  '--psp-datagrid--hover--border-color': 'hsl(var(--muted-foreground))',
  '--psp-datagrid--zebra--color': 'hsl(var(--muted) / 0.35)',
  '--psp-panel-titlebar--height': '0px',
} as const;
const PERSPECTIVE_THEME_STYLE = PERSPECTIVE_THEME_PROPERTIES as CSSProperties;
const GROUP_ORDER = [...OPERATOR_TABLE_INDEX_ORDER] satisfies OperatorTableIndexKey[];
const AGGREGATION_OPTIONS = AGG_MODES.filter(mode => mode !== 'value').map(mode => ({
  value: mode,
  label: mode,
}));
const NO_AGGREGATION_OPTIONS = [{ value: '--', label: '--' }];

let perspectiveReady: Promise<typeof import('@perspective-dev/client').default> | undefined;

function initializePerspective() {
  perspectiveReady ??= Promise.all([
    import('@perspective-dev/client'),
    import('@perspective-dev/viewer'),
    import('@perspective-dev/viewer-datagrid'),
  ])
    .then(async ([perspectiveModule, viewerModule]) => {
      await viewerModule.default.init({
        server: () => fetch(serverWasmUrl),
        viewer: () => fetch(viewerWasmUrl),
      });
      return perspectiveModule.default;
    })
    .catch(error => {
      perspectiveReady = undefined;
      throw error;
    });
  return perspectiveReady;
}

function hidePanelChrome(viewer: HTMLPerspectiveViewerElement) {
  const plugin = viewer.getPlugin() as HTMLElement | undefined;
  if (plugin instanceof HTMLElement) {
    applyPerspectiveTheme(plugin);
  }
  for (const tab of viewer.querySelectorAll<HTMLElement>('perspective-viewer-tab')) {
    applyPerspectiveTheme(tab);
    const root = tab.shadowRoot;
    if (!root || root.getElementById(PANEL_CHROME_STYLE_ID)) {
      continue;
    }

    const style = document.createElement('style');
    style.id = PANEL_CHROME_STYLE_ID;
    style.textContent = ':host { display: none !important; }';
    root.append(style);
  }
}

function applyPerspectiveTheme(element: HTMLElement) {
  for (const [property, value] of Object.entries(PERSPECTIVE_THEME_PROPERTIES)) {
    element.style.setProperty(property, value);
  }
}

function perspectiveSortsEqual(
  left: readonly PerspectiveSort[],
  right: readonly PerspectiveSort[]
): boolean {
  return (
    left.length === right.length &&
    left.every(
      ([leftColumn, leftDirection], index) =>
        leftColumn === right[index]?.[0] && leftDirection === right[index]?.[1]
    )
  );
}

function serializeViewerDataKey(
  groupBy: readonly string[],
  columns: readonly string[],
  effectiveAggMode: AggMode,
  includedPlanIds: readonly string[]
): string {
  return JSON.stringify([groupBy, columns, effectiveAggMode, includedPlanIds]);
}

function serializeHoveredStatsKey(
  columns: readonly string[],
  includedPlanIds: readonly string[]
): string {
  return JSON.stringify([columns, includedPlanIds]);
}

type HoveredStatColumnBase = Omit<HoveredStatInfo, 'aggMode'>;

async function computePerspectiveColorRanges(
  table: Table,
  columns: readonly string[],
  groupBy: readonly string[],
  includedPlanIds: readonly string[],
  effectiveAggMode: AggMode
): Promise<Map<string, ScaleRange>> {
  if (columns.length === 0 || includedPlanIds.length === 0) {
    return new Map();
  }

  const view = await table.view({
    columns: [...columns],
    group_by: [...groupBy],
    aggregates: buildPerspectiveAggregates(columns, effectiveAggMode),
    ...buildPerspectiveRowFilter(columns, includedPlanIds),
  });
  try {
    if (groupBy.length > 0) {
      await view.set_depth(groupBy.length);
    }
    const columnsData = (await view.to_columns()) as Record<string, ReadonlyArray<unknown>>;
    return computePerspectiveLeafRanges(columnsData, columns, groupBy.length);
  } finally {
    await view.delete();
  }
}

async function computePerspectiveHoveredStatColumns(
  table: Table,
  columns: readonly string[],
  includedPlanIds: readonly string[]
): Promise<Map<string, HoveredStatColumnBase>> {
  if (columns.length === 0 || includedPlanIds.length === 0) {
    return new Map();
  }

  const view = await table.view({
    columns: ['Operator ID', ...columns],
    filter: [['Plan ID', 'in', [...includedPlanIds]]],
  });
  try {
    const columnsData = (await view.to_columns()) as Record<string, ReadonlyArray<unknown>>;
    const operatorIds = columnsData['Operator ID'] ?? [];
    return new Map(
      columns.flatMap(column => {
        const rawValues = columnsData[column] ?? [];
        const values = new Map<string, number>();
        for (let index = 0; index < operatorIds.length; index += 1) {
          const operatorId = operatorIds[index];
          const value = rawValues[index];
          if (
            typeof operatorId === 'string' &&
            typeof value === 'number' &&
            Number.isFinite(value)
          ) {
            values.set(operatorId, value);
          }
        }
        if (values.size === 0) {
          return [];
        }
        const range = computeScaleRange([...values.values()]);
        return [[column, { name: column, values, ...range }]];
      })
    );
  } finally {
    await view.delete();
  }
}

interface PerspectiveOperatorTableProps {
  engineId: string;
  queryId: string;
  queryBundle: QueryBundle<EntityRef>;
}

export function PerspectiveOperatorTable({
  engineId,
  queryId,
  queryBundle,
}: PerspectiveOperatorTableProps) {
  const viewerRef = useRef<HTMLPerspectiveViewerElement | null>(null);
  const [viewer, setViewer] = useState<HTMLPerspectiveViewerElement | null>(null);
  const viewerQueueRef = useRef<Promise<void>>(Promise.resolve());
  const activeSessionRef = useRef(0);
  const loadedSessionRef = useRef(0);
  const tableRef = useRef<Table | undefined>(undefined);
  const groupByRef = useRef<string[]>([]);
  const columnsRef = useRef<string[]>([]);
  const colorRangesRef = useRef<ReadonlyMap<string, ScaleRange>>(new Map());
  const hoveredStatColumnsRef = useRef<ReadonlyMap<string, HoveredStatColumnBase>>(new Map());
  const hoveredColumnRef = useRef<string | null>(null);
  const colorRangeGenerationRef = useRef(0);
  const hoveredStatGenerationRef = useRef(0);
  const lastViewerDataKeyRef = useRef('');
  const lastColorRangeKeyRef = useRef('');
  const lastHoveredStatsKeyRef = useRef('');
  const lastViewerSortRef = useRef<PerspectiveSort[]>([]);
  const cellStylesRef = useRef<PerspectiveCellStyleHandle | null>(null);

  const { theme } = useTheme();
  const isDark = theme === THEME_DARK;
  const perspectiveTheme = isDark ? 'Pro Dark' : 'Pro Light';

  const [nodeColorPalette] = useNodeColorPalette();
  const [selectedScaleType] = useSelectedScaleType();
  const setHoveredStat = useSetHoveredStat();
  const resolveOperatorTypeColor = useColorResolver(COLOR_REGISTRY_KEYS.OPERATOR_TYPES);

  const selectedPlanId = useSelectedPlanId();
  const includedPlanIds = useMemo(() => {
    if (!selectedPlanId || !queryBundle.entities.plans[selectedPlanId]) {
      return [];
    }

    const childrenByParent = new Map<string | null, string[]>();
    for (const plan of Object.values(queryBundle.entities.plans)) {
      const children = childrenByParent.get(plan.parent) ?? [];
      children.push(plan.id);
      childrenByParent.set(plan.parent, children);
    }

    const included = new Set<string>();
    const pending = [selectedPlanId];
    while (pending.length > 0) {
      const id = pending.pop()!;
      if (included.has(id)) {
        continue;
      }
      included.add(id);
      pending.push(...(childrenByParent.get(id) ?? []));
    }
    return [...included].sort();
  }, [queryBundle.entities.plans, selectedPlanId]);

  const includedPlanIdSet = useMemo(() => new Set(includedPlanIds), [includedPlanIds]);
  const groupRows = useMemo(
    () => buildOperatorGroupRows(queryBundle.entities, includedPlanIdSet),
    [includedPlanIdSet, queryBundle.entities]
  );
  const numericFormats = useMemo(
    () => buildOperatorNumericFormats(queryBundle.entities, includedPlanIdSet),
    [includedPlanIdSet, queryBundle.entities]
  );

  const { data, isLoading, error } = useOperatorTable({ engineId, queryId });
  const [renderError, setRenderError] = useState<Error | null>(null);
  const [controls, setControls] = useState<PerspectiveControls | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(true);
  const {
    aggMode,
    setAggMode,
    selectedStats,
    statOrder,
    orderedStatNames,
    visibleStats,
    visibleIndexOrder,
    activeIndexKeys,
    isAggregating,
    handleToggleIndex,
    handleSetIndexOrder,
    handleSetEnabledIndices,
    handleToggleStat,
    handleSelectAllStats,
    handleSelectNoStats,
    handleSetStatOrder,
    sorting,
    setSorting,
    resetControls,
  } = useStatGroupTableControls<OperatorTableIndexKey, OperatorTableGroupRow>({
    baseIndexOrder: GROUP_ORDER,
    defaultEnabled: DEFAULT_OPERATOR_TABLE_ENABLED,
    allStatNames: controls?.columnOptions.map(option => option.value) ?? [],
    persistKey: OPERATOR_TABLE_PERSIST_KEY,
    rows: groupRows,
    getRowIndexId: getOperatorTableGroupId,
  });

  const effectiveAggMode: AggMode = isAggregating ? aggMode : 'value';
  const hoveredAggMode: AggMode = isAggregating ? (aggMode === 'value' ? 'sum' : aggMode) : 'sum';

  const groupBy = useMemo(
    () => (controls ? resolvePerspectiveGroupBy(controls.groupByOptions, activeIndexKeys) : []),
    [activeIndexKeys, controls]
  );
  const columns = useMemo(() => {
    const available = new Set(controls?.columnOptions.map(option => option.value) ?? []);
    return visibleStats.filter(column => available.has(column));
  }, [controls?.columnOptions, visibleStats]);

  const latestRef = useRef({
    activeIndexKeys,
    selectedStats,
    statOrder,
    orderedStatNames,
    aggMode,
    hoveredAggMode,
    sorting,
    includedPlanIds,
    groupRows,
    numericFormats: numericFormats as ReadonlyMap<string, OperatorNumericFormat>,
    quantitySpecs: queryBundle.quantity_specs,
    resolveOperatorTypeColor,
    nodeColorPalette,
    selectedScaleType,
    isDark,
    perspectiveTheme,
  });
  useLayoutEffect(() => {
    latestRef.current = {
      activeIndexKeys,
      selectedStats,
      statOrder,
      orderedStatNames,
      aggMode,
      hoveredAggMode,
      sorting,
      includedPlanIds,
      groupRows,
      numericFormats,
      quantitySpecs: queryBundle.quantity_specs,
      resolveOperatorTypeColor,
      nodeColorPalette,
      selectedScaleType,
      isDark,
      perspectiveTheme,
    };
  });

  const slots = useTabActionSlots();
  const handleViewerRef = useCallback((element: HTMLPerspectiveViewerElement | null) => {
    viewerRef.current = element;
    element?.setAttribute('theme', latestRef.current.perspectiveTheme);
    setViewer(element);
  }, []);

  const enqueueViewerTask = useCallback((task: () => Promise<void>) => {
    const next = viewerQueueRef.current.then(task, task);
    viewerQueueRef.current = next.catch(() => {});
    return next;
  }, []);

  const publishHoveredColumn = useCallback(
    (column: string | null) => {
      hoveredColumnRef.current = column;
      if (!column) {
        setHoveredStat(null);
        return;
      }
      const entry = hoveredStatColumnsRef.current.get(column);
      setHoveredStat(entry ? { ...entry, aggMode: latestRef.current.hoveredAggMode } : null);
    },
    [setHoveredStat]
  );

  useEffect(() => () => setHoveredStat(null), [setHoveredStat]);

  useEffect(() => {
    if (hoveredColumnRef.current) {
      publishHoveredColumn(hoveredColumnRef.current);
    }
  }, [hoveredAggMode, publishHoveredColumn]);

  useEffect(() => {
    cellStylesRef.current?.restyle();
  }, [
    isDark,
    nodeColorPalette,
    numericFormats,
    queryBundle.quantity_specs,
    resolveOperatorTypeColor,
    selectedScaleType,
  ]);

  useEffect(() => {
    const currentViewer = viewerRef.current;
    if (!currentViewer) {
      return;
    }
    currentViewer.setAttribute('theme', perspectiveTheme);
    const sessionId = activeSessionRef.current;
    if (loadedSessionRef.current !== sessionId || sessionId === 0) {
      return;
    }
    void enqueueViewerTask(async () => {
      if (loadedSessionRef.current !== sessionId || viewerRef.current !== currentViewer) {
        return;
      }
      await currentViewer.restore({ theme: perspectiveTheme });
      hidePanelChrome(currentViewer);
    });
  }, [enqueueViewerTask, perspectiveTheme]);

  useEffect(() => {
    const currentViewer = viewerRef.current;
    if (!currentViewer || loadedSessionRef.current === 0) {
      return;
    }
    const frame = requestAnimationFrame(() => {
      void currentViewer.resize();
    });
    return () => cancelAnimationFrame(frame);
  }, [settingsOpen]);

  const refreshColorRanges = useCallback(
    async (
      sessionId: number,
      table: Table,
      nextColumns: readonly string[],
      nextGroupBy: readonly string[],
      nextIncludedPlanIds: readonly string[],
      nextEffectiveAggMode: AggMode
    ) => {
      const generation = ++colorRangeGenerationRef.current;
      const ranges = await computePerspectiveColorRanges(
        table,
        nextColumns,
        nextGroupBy,
        nextIncludedPlanIds,
        nextEffectiveAggMode
      );
      if (
        generation !== colorRangeGenerationRef.current ||
        sessionId !== activeSessionRef.current ||
        table !== tableRef.current
      ) {
        return;
      }
      colorRangesRef.current = ranges;
      cellStylesRef.current?.restyle();
    },
    []
  );

  const refreshHoveredStatColumns = useCallback(
    async (
      sessionId: number,
      table: Table,
      nextColumns: readonly string[],
      nextIncludedPlanIds: readonly string[]
    ) => {
      const generation = ++hoveredStatGenerationRef.current;
      const hoveredColumns = await computePerspectiveHoveredStatColumns(
        table,
        nextColumns,
        nextIncludedPlanIds
      );
      if (
        generation !== hoveredStatGenerationRef.current ||
        sessionId !== activeSessionRef.current ||
        table !== tableRef.current
      ) {
        return;
      }
      hoveredStatColumnsRef.current = hoveredColumns;
      if (hoveredColumnRef.current) {
        publishHoveredColumn(hoveredColumnRef.current);
      }
    },
    [publishHoveredColumn]
  );

  useEffect(() => {
    if (!viewer || !data) {
      return;
    }

    const sessionId = ++activeSessionRef.current;
    loadedSessionRef.current = 0;
    lastViewerDataKeyRef.current = '';
    lastColorRangeKeyRef.current = '';
    lastHoveredStatsKeyRef.current = '';
    lastViewerSortRef.current = [];

    let client: Client | undefined;
    let table: Table | undefined;
    let viewerLoaded = false;
    let handleConfigUpdate: (() => void) | undefined;

    const cleanupResources = async () => {
      if (viewerLoaded) {
        viewerLoaded = false;
        try {
          await viewer.delete();
        } catch {
          // Viewer may already be disconnected during teardown.
        }
      }
      if (table) {
        const currentTable = table;
        table = undefined;
        try {
          await currentTable.delete({ lazy: true });
        } catch {
          // Worker may already be terminating.
        }
      }
      if (client) {
        const currentClient = client;
        client = undefined;
        try {
          await currentClient.terminate();
        } catch {
          // Ignore worker termination failures on teardown.
        }
      }
    };

    void enqueueViewerTask(async () => {
      if (sessionId !== activeSessionRef.current) {
        return;
      }
      setRenderError(null);
      setControls(null);

      try {
        const perspective = await initializePerspective();
        if (sessionId !== activeSessionRef.current) {
          return;
        }

        client = await perspective.worker();
        if (sessionId !== activeSessionRef.current) {
          await cleanupResources();
          return;
        }

        const tableName = `operators-${engineId}-${queryId}`;
        const bytes = data.slice().buffer as ArrayBuffer;
        table = await client.table(bytes, { name: tableName });
        const schema = await table.schema();
        if (sessionId !== activeSessionRef.current) {
          await cleanupResources();
          return;
        }

        const nextControls = buildPerspectiveControls(schema);
        const snapshot = latestRef.current;
        const initialGroupBy = resolvePerspectiveGroupBy(
          nextControls.groupByOptions,
          snapshot.activeIndexKeys
        );
        const initialColumns = resolvePerspectiveColumns(
          nextControls.columnOptions,
          snapshot.selectedStats,
          snapshot.statOrder
        );
        const initialIsAggregating = areOperatorRowsAggregating(
          snapshot.groupRows,
          initialGroupBy.filter(isOperatorTableIndexKey)
        );
        const initialEffectiveAggMode: AggMode = initialIsAggregating ? snapshot.aggMode : 'value';
        const initialSort = buildPerspectiveSort(snapshot.sorting);
        const initialIncludedPlanIds = snapshot.includedPlanIds;

        groupByRef.current = initialGroupBy;
        columnsRef.current = initialColumns;
        tableRef.current = table;

        await viewer.load(client);
        viewerLoaded = true;
        if (sessionId !== activeSessionRef.current) {
          await cleanupResources();
          return;
        }

        await viewer.restore({
          table: tableName,
          plugin: 'Datagrid',
          group_by: initialGroupBy,
          split_by: [],
          columns: initialColumns,
          columns_config: buildPerspectiveColumnConfig(initialColumns),
          aggregates: buildPerspectiveAggregates(initialColumns, initialEffectiveAggMode),
          sort: initialSort,
          ...buildPerspectiveRowFilter(initialColumns, initialIncludedPlanIds),
          settings: false,
          theme: snapshot.perspectiveTheme,
        });
        if (sessionId !== activeSessionRef.current) {
          await cleanupResources();
          return;
        }

        const initialDataKey = serializeViewerDataKey(
          initialGroupBy,
          initialColumns,
          initialEffectiveAggMode,
          initialIncludedPlanIds
        );
        lastViewerDataKeyRef.current = initialDataKey;
        lastColorRangeKeyRef.current = initialDataKey;
        lastHoveredStatsKeyRef.current = serializeHoveredStatsKey(
          initialColumns,
          initialIncludedPlanIds
        );
        lastViewerSortRef.current = initialSort;

        hidePanelChrome(viewer);
        handleConfigUpdate = () => {
          if (sessionId !== activeSessionRef.current) {
            return;
          }
          void viewer
            .save()
            .then(config => {
              if (sessionId !== activeSessionRef.current) {
                return;
              }
              const nextSort = parsePerspectiveSort(config.sort);
              const perspectiveSort = buildPerspectiveSort(nextSort);
              lastViewerSortRef.current = perspectiveSort;
              const currentSort = buildPerspectiveSort(latestRef.current.sorting);
              if (!perspectiveSortsEqual(currentSort, perspectiveSort)) {
                setSorting(nextSort);
              }
            })
            .catch(() => {});
        };
        viewer.addEventListener('perspective-config-update', handleConfigUpdate);

        cellStylesRef.current?.dispose();
        cellStylesRef.current =
          installPerspectiveCellStyles(
            viewer,
            () => groupByRef.current,
            () => columnsRef.current,
            (draggedColumn, targetColumn, position) => {
              const nextColumns = reorderPerspectiveColumns(
                columnsRef.current,
                draggedColumn,
                targetColumn,
                position
              );
              columnsRef.current = nextColumns;
              const selected = new Set(nextColumns);
              handleSetStatOrder([
                ...nextColumns,
                ...latestRef.current.orderedStatNames.filter(column => !selected.has(column)),
              ]);
            },
            value => latestRef.current.resolveOperatorTypeColor(value),
            (value, column) => {
              const displayName = displayPerspectiveColumnName(column);
              const format = latestRef.current.numericFormats.get(displayName);
              const fieldName =
                format?.fieldName ?? (displayName === 'Duration (s)' ? 'duration_s' : displayName);
              return formatStatValue(
                value,
                fieldName,
                latestRef.current.quantitySpecs,
                format?.quantity
              );
            },
            () => ({
              ranges: colorRangesRef.current,
              scaleType: latestRef.current.selectedScaleType,
              palette: latestRef.current.nodeColorPalette,
              darkMode: latestRef.current.isDark,
            }),
            publishHoveredColumn
          ) ?? null;

        await Promise.all([
          refreshColorRanges(
            sessionId,
            table,
            initialColumns,
            initialGroupBy,
            initialIncludedPlanIds,
            initialEffectiveAggMode
          ),
          refreshHoveredStatColumns(sessionId, table, initialColumns, initialIncludedPlanIds),
        ]);
        if (sessionId !== activeSessionRef.current) {
          await cleanupResources();
          return;
        }

        await cellStylesRef.current?.fitColumnsToContent();
        if (sessionId !== activeSessionRef.current) {
          await cleanupResources();
          return;
        }

        loadedSessionRef.current = sessionId;
        setControls(nextControls);
      } catch (cause) {
        await cleanupResources();
        if (sessionId === activeSessionRef.current) {
          setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
        }
      }
    });

    return () => {
      if (activeSessionRef.current === sessionId) {
        activeSessionRef.current += 1;
      }
      loadedSessionRef.current = 0;
      tableRef.current = undefined;
      colorRangesRef.current = new Map();
      hoveredStatColumnsRef.current = new Map();
      hoveredColumnRef.current = null;
      cellStylesRef.current?.dispose();
      cellStylesRef.current = null;
      setHoveredStat(null);
      if (handleConfigUpdate) {
        viewer.removeEventListener('perspective-config-update', handleConfigUpdate);
      }
      void enqueueViewerTask(cleanupResources);
    };
  }, [
    data,
    engineId,
    enqueueViewerTask,
    handleSetStatOrder,
    publishHoveredColumn,
    queryId,
    refreshColorRanges,
    refreshHoveredStatColumns,
    setHoveredStat,
    setSorting,
    viewer,
  ]);

  useEffect(() => {
    const sessionId = loadedSessionRef.current;
    const table = tableRef.current;
    const currentViewer = viewerRef.current;
    if (!controls || sessionId === 0 || !table || !currentViewer) {
      return;
    }

    groupByRef.current = groupBy;
    columnsRef.current = columns;
    const dataKey = serializeViewerDataKey(groupBy, columns, effectiveAggMode, includedPlanIds);

    if (dataKey !== lastViewerDataKeyRef.current) {
      lastViewerDataKeyRef.current = dataKey;
      void enqueueViewerTask(async () => {
        if (loadedSessionRef.current !== sessionId || viewerRef.current !== currentViewer) {
          return;
        }
        try {
          await currentViewer.restore({
            group_by: groupBy,
            columns,
            columns_config: buildPerspectiveColumnConfig(columns),
            aggregates: buildPerspectiveAggregates(columns, effectiveAggMode),
            ...buildPerspectiveRowFilter(columns, includedPlanIds),
          });
        } catch (cause) {
          if (sessionId === activeSessionRef.current) {
            setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
          }
        }
      });
    }

    if (dataKey !== lastColorRangeKeyRef.current) {
      lastColorRangeKeyRef.current = dataKey;
      void refreshColorRanges(
        sessionId,
        table,
        columns,
        groupBy,
        includedPlanIds,
        effectiveAggMode
      ).catch(cause => {
        if (sessionId === activeSessionRef.current) {
          setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
        }
      });
    }
  }, [
    columns,
    controls,
    effectiveAggMode,
    enqueueViewerTask,
    groupBy,
    includedPlanIds,
    refreshColorRanges,
  ]);

  useEffect(() => {
    const sessionId = loadedSessionRef.current;
    const table = tableRef.current;
    if (!controls || sessionId === 0 || !table) {
      return;
    }

    const hoverKey = serializeHoveredStatsKey(columns, includedPlanIds);
    if (hoverKey === lastHoveredStatsKeyRef.current) {
      return;
    }
    lastHoveredStatsKeyRef.current = hoverKey;
    void refreshHoveredStatColumns(sessionId, table, columns, includedPlanIds).catch(cause => {
      if (sessionId === activeSessionRef.current) {
        setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
      }
    });
  }, [columns, controls, includedPlanIds, refreshHoveredStatColumns]);

  useEffect(() => {
    const sessionId = loadedSessionRef.current;
    const currentViewer = viewerRef.current;
    if (!controls || sessionId === 0 || !currentViewer) {
      return;
    }

    const nextSort = buildPerspectiveSort(sorting);
    if (perspectiveSortsEqual(nextSort, lastViewerSortRef.current)) {
      return;
    }
    lastViewerSortRef.current = nextSort;
    void enqueueViewerTask(async () => {
      if (loadedSessionRef.current !== sessionId || viewerRef.current !== currentViewer) {
        return;
      }
      try {
        await currentViewer.restore({ sort: nextSort });
      } catch (cause) {
        if (sessionId === activeSessionRef.current) {
          setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
        }
      }
    });
  }, [controls, enqueueViewerTask, sorting]);

  const reorderGroupBy = (orderedGroups: string[]) => {
    const selectedGroups = orderedGroups.filter(isOperatorTableIndexKey);
    const selected = new Set(selectedGroups);
    handleSetIndexOrder([
      ...selectedGroups,
      ...visibleIndexOrder.filter(group => !selected.has(group)),
    ]);
  };

  const reorderColumns = (orderedColumns: string[]) => {
    const selected = new Set(orderedColumns);
    handleSetStatOrder([
      ...orderedColumns,
      ...orderedStatNames.filter(column => !selected.has(column)),
    ]);
  };

  if (!selectedPlanId) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-muted-foreground">
        Select a plan on the left to view operators
      </div>
    );
  }

  if (isLoading) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-muted-foreground">
        Loading operator data…
      </div>
    );
  }

  const displayedError = error ?? renderError;
  if (displayedError) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-destructive">
        Unable to load operator pivot: {displayedError.message}
      </div>
    );
  }

  return (
    <div className="flex h-full min-h-0 flex-col">
      {slots?.rightSlot &&
        createPortal(
          <>
            <Button
              type="button"
              variant="ghost"
              size="icon-xs"
              onClick={resetControls}
              title="Reset table"
              aria-label="Reset table"
              disabled={!controls}
            >
              <RotateCcw />
            </Button>
            <Button
              type="button"
              variant={settingsOpen ? 'secondary' : 'ghost'}
              size="icon-xs"
              onClick={() => setSettingsOpen(open => !open)}
              title={settingsOpen ? 'Close table settings' : 'Open table settings'}
              aria-label={settingsOpen ? 'Close table settings' : 'Open table settings'}
              aria-controls="perspective-table-settings"
              aria-expanded={settingsOpen}
              disabled={!controls}
            >
              <Settings2 />
            </Button>
          </>,
          slots.rightSlot
        )}
      <div className="flex min-h-0 flex-1">
        <perspective-viewer
          ref={handleViewerRef}
          className="block min-h-0 min-w-0 flex-1 bg-background"
          style={PERSPECTIVE_THEME_STYLE}
          aria-label="Operator pivot table"
        />
        {settingsOpen && controls && (
          <aside
            id="perspective-table-settings"
            aria-label="Table settings"
            className="w-80 shrink-0 overflow-y-auto border-l border-border bg-card p-3"
          >
            <h2 className="mb-4 text-sm font-semibold text-foreground">Table Settings</h2>
            <div className="space-y-6">
              <label className="flex flex-col gap-1">
                <span className="text-xs text-muted-foreground">Aggregation</span>
                <SelectField
                  ariaLabel="Aggregation"
                  options={isAggregating ? AGGREGATION_OPTIONS : NO_AGGREGATION_OPTIONS}
                  value={isAggregating ? (aggMode === 'value' ? 'sum' : aggMode) : '--'}
                  onValueChange={value => {
                    if (value) {
                      setAggMode(value as AggMode);
                    }
                  }}
                  clearable={false}
                  disabled={!isAggregating}
                  triggerClassName="h-8 w-full"
                />
              </label>
              <OptionMultiSelect
                label="Group by"
                labelPosition="above"
                triggerText="Select groups"
                options={controls.groupByOptions}
                selectedOptionIds={new Set(groupBy)}
                onToggleOption={value => {
                  if (isOperatorTableIndexKey(value)) {
                    handleToggleIndex(value);
                  }
                }}
                onReorderOptions={reorderGroupBy}
                onSelectAllOptions={() =>
                  handleSetEnabledIndices(
                    controls.groupByOptions
                      .map(option => option.value)
                      .filter(isOperatorTableIndexKey)
                  )
                }
                onSelectNoOptions={() => handleSetEnabledIndices([])}
                searchPlaceholder="Search group fields…"
                emptyMessage="No group fields found"
                noneSelectedText="No grouping"
                optionClassName="font-mono"
                selectedBadgesLayout="list"
                className="gap-x-2 gap-y-2 border-0 p-0"
                triggerClassName="min-w-0"
                badgesClassName="pt-1"
              />
              <OptionMultiSelect
                label="Columns"
                labelPosition="above"
                triggerText="Select columns"
                options={controls.columnOptions}
                selectedOptionIds={
                  selectedStats ?? new Set(controls.columnOptions.map(o => o.value))
                }
                onToggleOption={handleToggleStat}
                onReorderOptions={reorderColumns}
                onSelectAllOptions={handleSelectAllStats}
                onSelectNoOptions={handleSelectNoStats}
                searchPlaceholder="Search columns…"
                emptyMessage="No columns found"
                noneSelectedText="None selected"
                optionClassName="font-mono"
                selectedBadgesLayout="list"
                className="gap-x-2 gap-y-2 border-0 p-0"
                triggerClassName="min-w-0"
                badgesClassName="pt-1"
              />
            </div>
          </aside>
        )}
      </div>
    </div>
  );
}
