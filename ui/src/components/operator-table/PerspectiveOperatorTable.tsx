// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { createPortal } from 'react-dom';
import type { Client, Table } from '@perspective-dev/client';
import type { HTMLPerspectiveViewerElement } from '@perspective-dev/viewer';
import '@perspective-dev/viewer/dist/css/themes.css';
import serverWasmUrl from '@perspective-dev/server/dist/wasm/perspective-server.wasm?url';
import viewerWasmUrl from '@perspective-dev/viewer/dist/wasm/perspective-viewer.wasm?url';
import { useOperatorTable } from '@quent/client';
import { Button, formatStatValue, OptionMultiSelect } from '@quent/components';
import {
  COLOR_REGISTRY_KEYS,
  useColorResolver,
  useNodeColorPalette,
  useSelectedPlanId,
  useSelectedScaleType,
  useSetHoveredStat,
  type HoveredStatInfo,
} from '@quent/hooks';
import {
  computeScaleRange,
  statisticFieldName,
  type EntityRef,
  type QueryBundle,
  type ScaleRange,
} from '@quent/utils';
import { RotateCcw, Settings2 } from 'lucide-react';
import { useTabActionSlots } from '@/components/TabActionSlots';
import { THEME_DARK, useTheme } from '@/contexts/ThemeContext';
import {
  computePerspectiveLeafRanges,
  installPerspectiveCellStyles,
  type PerspectiveCellStyleHandle,
} from './perspectiveCellStyles';
import {
  buildPerspectiveColumnConfig,
  buildPerspectiveControls,
  defaultPerspectiveGroupBy,
  displayPerspectiveColumnName,
  reorderPerspectiveColumns,
  togglePerspectiveControl,
  type PerspectiveControls,
} from './perspectiveControls';
import { buildOperatorRows } from './utils';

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

let perspectiveReady: Promise<typeof import('@perspective-dev/client').default> | undefined;

function initializePerspective() {
  perspectiveReady ??= Promise.all([
    import('@perspective-dev/client'),
    import('@perspective-dev/viewer'),
    import('@perspective-dev/viewer-datagrid'),
  ]).then(async ([perspectiveModule, viewerModule]) => {
    await viewerModule.default.init({
      server: () => fetch(serverWasmUrl),
      viewer: () => fetch(viewerWasmUrl),
    });
    return perspectiveModule.default;
  });
  return perspectiveReady;
}

function hidePanelChrome(viewer: HTMLPerspectiveViewerElement) {
  const plugin = viewer.getPlugin() as HTMLElement | undefined;
  if (plugin) {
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

async function computePerspectiveColorRanges(
  table: Table,
  columns: readonly string[],
  groupBy: readonly string[],
  includedPlanIds: readonly string[]
): Promise<Map<string, ScaleRange>> {
  if (columns.length === 0) {
    return new Map();
  }

  const view = await table.view({
    columns: [...columns],
    group_by: [...groupBy],
    filter: [['Plan ID', 'in', [...includedPlanIds]]],
  });
  try {
    if (groupBy.length > 0) {
      await view.set_depth(groupBy.length);
    }
    const rows = (await view.to_json()) as Array<Record<string, unknown>>;
    return computePerspectiveLeafRanges(rows, columns, groupBy.length);
  } finally {
    view.free();
  }
}

async function computePerspectiveHoveredStats(
  table: Table,
  columns: readonly string[],
  includedPlanIds: readonly string[]
): Promise<Map<string, HoveredStatInfo>> {
  if (columns.length === 0) {
    return new Map();
  }

  const view = await table.view({
    columns: ['Operator ID', ...columns],
    filter: [['Plan ID', 'in', [...includedPlanIds]]],
  });
  try {
    const rows = (await view.to_json()) as Array<Record<string, unknown>>;
    return new Map(
      columns.flatMap(column => {
        const values = new Map<string, number>();
        for (const row of rows) {
          const operatorId = row['Operator ID'];
          const value = row[column];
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
        return [[column, { name: column, values, ...range, aggMode: 'sum' as const }]];
      })
    );
  } finally {
    view.free();
  }
}

interface PerspectiveOperatorTableProps {
  engineId: string;
  queryId: string;
  queryBundle: QueryBundle<EntityRef>;
}

interface PerspectiveNumericFormat {
  fieldName: string;
  quantity?: string;
}

export function PerspectiveOperatorTable({
  engineId,
  queryId,
  queryBundle,
}: PerspectiveOperatorTableProps) {
  const viewerRef = useRef<HTMLPerspectiveViewerElement>(null);
  const loadedRef = useRef(false);
  const tableRef = useRef<Table | undefined>(undefined);
  const includedPlanIdsRef = useRef<string[]>([]);
  const groupByRef = useRef<string[]>([]);
  const columnsRef = useRef<string[]>([]);
  const colorRangesRef = useRef<ReadonlyMap<string, ScaleRange>>(new Map());
  const hoveredStatsRef = useRef<ReadonlyMap<string, HoveredStatInfo>>(new Map());
  const colorRangeGenerationRef = useRef(0);
  const cellStylesRef = useRef<PerspectiveCellStyleHandle | null>(null);
  const { theme } = useTheme();
  const isDark = theme === THEME_DARK;
  const perspectiveTheme = isDark ? 'Pro Dark' : 'Pro Light';
  const [nodeColorPalette] = useNodeColorPalette();
  const [selectedScaleType] = useSelectedScaleType();
  const setHoveredStat = useSetHoveredStat();
  const resolveOperatorTypeColor = useColorResolver(COLOR_REGISTRY_KEYS.OPERATOR_TYPES);
  const resolveOperatorTypeColorRef = useRef(resolveOperatorTypeColor);
  const nodeColorPaletteRef = useRef(nodeColorPalette);
  const selectedScaleTypeRef = useRef(selectedScaleType);
  const darkModeRef = useRef(isDark);
  const selectedPlanId = useSelectedPlanId();
  const { data, isLoading, error } = useOperatorTable({ engineId, queryId });
  const [renderError, setRenderError] = useState<Error | null>(null);
  const [controls, setControls] = useState<PerspectiveControls | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(true);
  const slots = useTabActionSlots();
  const setViewerRef = useCallback(
    (viewer: HTMLPerspectiveViewerElement | null) => {
      viewerRef.current = viewer;
      viewer?.setAttribute('theme', perspectiveTheme);
    },
    [perspectiveTheme]
  );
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
  const numericFormats = useMemo(() => {
    const formats = new Map<string, { fieldName: string; quantities: Set<string | undefined> }>();
    const rows = buildOperatorRows(queryBundle.entities, new Set(includedPlanIds));
    for (const field of rows.flatMap(row => row.stats)) {
      const current = formats.get(field.key);
      if (current) {
        current.quantities.add(field.quantity);
      } else {
        formats.set(field.key, {
          fieldName: statisticFieldName(field),
          quantities: new Set([field.quantity]),
        });
      }
    }
    return new Map<string, PerspectiveNumericFormat>(
      [...formats].map(([column, format]) => [
        column,
        {
          fieldName: format.fieldName,
          ...(format.quantities.size === 1 && !format.quantities.has(undefined)
            ? { quantity: [...format.quantities][0] }
            : {}),
        },
      ])
    );
  }, [includedPlanIds, queryBundle.entities]);
  const numericFormatsRef = useRef(numericFormats);
  const quantitySpecsRef = useRef(queryBundle.quantity_specs);

  useEffect(() => {
    includedPlanIdsRef.current = includedPlanIds;
  }, [includedPlanIds]);

  useEffect(() => {
    numericFormatsRef.current = numericFormats;
    quantitySpecsRef.current = queryBundle.quantity_specs;
    cellStylesRef.current?.restyle();
  }, [numericFormats, queryBundle.quantity_specs]);

  useEffect(() => {
    resolveOperatorTypeColorRef.current = resolveOperatorTypeColor;
    cellStylesRef.current?.restyle();
  }, [resolveOperatorTypeColor]);

  useEffect(() => {
    nodeColorPaletteRef.current = nodeColorPalette;
    cellStylesRef.current?.restyle();
  }, [nodeColorPalette]);

  useEffect(() => {
    selectedScaleTypeRef.current = selectedScaleType;
    cellStylesRef.current?.restyle();
  }, [selectedScaleType]);

  useEffect(() => {
    const viewer = viewerRef.current;
    darkModeRef.current = isDark;
    cellStylesRef.current?.restyle();
    if (!viewer) {
      return;
    }
    viewer.setAttribute('theme', perspectiveTheme);
    if (loadedRef.current) {
      void viewer
        .restore({ theme: perspectiveTheme })
        .then(() => hidePanelChrome(viewer))
        .catch(() => {});
    }
  }, [isDark, perspectiveTheme]);

  useEffect(() => {
    const viewer = viewerRef.current;
    if (!viewer || !loadedRef.current) {
      return;
    }
    const frame = requestAnimationFrame(() => {
      void viewer.resize();
    });
    return () => cancelAnimationFrame(frame);
  }, [settingsOpen]);

  const refreshColorRanges = useCallback(async () => {
    const table = tableRef.current;
    const generation = ++colorRangeGenerationRef.current;
    if (!table) {
      colorRangesRef.current = new Map();
      hoveredStatsRef.current = new Map();
      return;
    }

    const [ranges, hoveredStats] = await Promise.all([
      computePerspectiveColorRanges(
        table,
        columnsRef.current,
        groupByRef.current,
        includedPlanIdsRef.current
      ),
      computePerspectiveHoveredStats(table, columnsRef.current, includedPlanIdsRef.current),
    ]);
    if (generation !== colorRangeGenerationRef.current || table !== tableRef.current) {
      return;
    }
    colorRangesRef.current = ranges;
    hoveredStatsRef.current = hoveredStats;
    cellStylesRef.current?.restyle();
  }, []);

  useEffect(() => {
    const viewer = viewerRef.current;
    if (!viewer || !data) {
      return;
    }

    let cancelled = false;
    let client: Client | undefined;
    let viewerLoaded = false;
    let viewerLoading = false;

    const load = async () => {
      setRenderError(null);
      setControls(null);
      loadedRef.current = false;
      const perspective = await initializePerspective();
      if (cancelled) {
        return;
      }

      client = await perspective.worker();
      const tableName = `operators-${engineId}-${queryId}`;
      const bytes = data.slice().buffer as ArrayBuffer;
      const table = await client.table(bytes, { name: tableName });
      const schema = await table.schema();
      const nextControls = buildPerspectiveControls(schema);
      groupByRef.current = nextControls.groupBy;
      columnsRef.current = nextControls.columns;

      if (cancelled) {
        client.terminate();
        return;
      }
      tableRef.current = table;

      viewerLoading = true;
      try {
        await viewer.load(client);
      } finally {
        viewerLoading = false;
      }
      viewerLoaded = true;
      if (cancelled) {
        await viewer.delete();
        client.terminate();
        return;
      }

      await viewer.restore({
        table: tableName,
        plugin: 'Datagrid',
        group_by: nextControls.groupBy,
        split_by: [],
        columns: nextControls.columns,
        columns_config: buildPerspectiveColumnConfig(nextControls.columns),
        filter: [['Plan ID', 'in', includedPlanIdsRef.current]],
        settings: false,
        theme: viewer.getAttribute('theme') ?? 'Pro Light',
      });
      if (cancelled) {
        return;
      }

      loadedRef.current = true;
      setControls(nextControls);
      hidePanelChrome(viewer);
      cellStylesRef.current?.dispose();
      cellStylesRef.current =
        installPerspectiveCellStyles(
          viewer,
          () => groupByRef.current,
          () => columnsRef.current,
          (draggedColumn, targetColumn, position) => {
            const columns = reorderPerspectiveColumns(
              columnsRef.current,
              draggedColumn,
              targetColumn,
              position
            );
            columnsRef.current = columns;
            setControls(current => (current ? { ...current, columns } : current));
            void viewer.restore({ columns }).catch(cause => {
              setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
            });
          },
          value => resolveOperatorTypeColorRef.current(value),
          (value, column) => {
            const displayName = displayPerspectiveColumnName(column);
            const format = numericFormatsRef.current.get(displayName);
            const fieldName =
              format?.fieldName ?? (displayName === 'Duration (s)' ? 'duration_s' : displayName);
            return formatStatValue(value, fieldName, quantitySpecsRef.current, format?.quantity);
          },
          () => ({
            ranges: colorRangesRef.current,
            scaleType: selectedScaleTypeRef.current,
            palette: nodeColorPaletteRef.current,
            darkMode: darkModeRef.current,
          }),
          column => setHoveredStat(column ? (hoveredStatsRef.current.get(column) ?? null) : null)
        ) ?? null;
      await refreshColorRanges();
    };

    void load().catch(cause => {
      if (!cancelled) {
        setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
      }
    });

    return () => {
      cancelled = true;
      loadedRef.current = false;
      tableRef.current = undefined;
      colorRangesRef.current = new Map();
      hoveredStatsRef.current = new Map();
      cellStylesRef.current?.dispose();
      cellStylesRef.current = null;
      if (viewerLoaded) {
        void viewer.delete().finally(() => client?.terminate());
      } else if (!viewerLoading) {
        client?.terminate();
      }
    };
  }, [data, engineId, queryId, refreshColorRanges, setHoveredStat]);

  useEffect(() => {
    const viewer = viewerRef.current;
    if (!viewer || !loadedRef.current) {
      return;
    }
    void viewer.restore({ filter: [['Plan ID', 'in', includedPlanIds]] }).catch(cause => {
      setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
    });
    void refreshColorRanges().catch(cause => {
      setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
    });
  }, [includedPlanIds, refreshColorRanges]);

  const restoreConfig = (update: {
    group_by?: string[];
    columns?: string[];
    columns_config?: ReturnType<typeof buildPerspectiveColumnConfig>;
  }) => {
    const viewer = viewerRef.current;
    if (!viewer || !loadedRef.current) {
      return;
    }
    void viewer.restore(update).catch(cause => {
      setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
    });
  };

  const setGroupBy = (groupBy: string[]) => {
    groupByRef.current = groupBy;
    setControls(current => (current ? { ...current, groupBy } : current));
    restoreConfig({ group_by: groupBy });
    void refreshColorRanges().catch(cause => {
      setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
    });
  };

  const setColumns = (columns: string[]) => {
    columnsRef.current = columns;
    setControls(current => (current ? { ...current, columns } : current));
    restoreConfig({ columns });
    void refreshColorRanges().catch(cause => {
      setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
    });
  };

  const resetControls = () => {
    if (!controls) {
      return;
    }
    const groupBy = defaultPerspectiveGroupBy(controls.groupByOptions);
    const columns = controls.columnOptions.map(option => option.value);
    groupByRef.current = groupBy;
    columnsRef.current = columns;
    setControls({ ...controls, groupBy, columns });
    restoreConfig({
      group_by: groupBy,
      columns,
      columns_config: buildPerspectiveColumnConfig(columns),
    });
    void refreshColorRanges().catch(cause => {
      setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
    });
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
          ref={setViewerRef}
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
              <OptionMultiSelect
                label="Group by"
                labelPosition="above"
                triggerText="Select groups"
                options={controls.groupByOptions}
                selectedOptionIds={new Set(controls.groupBy)}
                onToggleOption={value =>
                  setGroupBy(togglePerspectiveControl(controls.groupBy, value))
                }
                onReorderOptions={setGroupBy}
                onSelectAllOptions={() =>
                  setGroupBy(controls.groupByOptions.map(option => option.value))
                }
                onSelectNoOptions={() => setGroupBy([])}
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
                selectedOptionIds={new Set(controls.columns)}
                onToggleOption={value =>
                  setColumns(togglePerspectiveControl(controls.columns, value))
                }
                onReorderOptions={setColumns}
                onSelectAllOptions={() =>
                  setColumns(controls.columnOptions.map(option => option.value))
                }
                onSelectNoOptions={() => setColumns([])}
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
