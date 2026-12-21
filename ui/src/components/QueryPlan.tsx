// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useCallback, useEffect, useMemo, useRef, useState, lazy, Suspense } from 'react';
import type { PanelImperativeHandle } from 'react-resizable-panels';
import { useQueryBundle, useDataFlow } from '@quent/client';
import { useQueryPlanVisualization } from '@/hooks/useQueryPlanVisualization';
import {
  Badge,
  getSelectedOperatorCountsByPlan,
  LoadingOverlay,
  TreeSelect,
} from '@quent/components';
import { thinScrollbarClass, type QueryPlanDataItem } from '@quent/components';
import {
  useSelectedOperatorIds,
  useSelectedPlanId,
  useSetSelectedPlanId,
  useSetHoveredWorkerId,
} from '@quent/hooks';
import {
  DAGNodeInfoPanel,
  DAGSelectionPopover,
  DAGSettingsPopover,
  DagPlayhead,
  useOperatorRuleSelection,
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from '@quent/components';
import {
  useDagNodeColoring,
  useDagEdgeWidthConfig,
  useDagEdgeColoring,
  useOperatorStatFields,
  usePortStatFields,
  useDataFlowSync,
  useDataFlowEnabled,
  isDataFlowAvailable,
  useDebouncedZoomRange,
  resolveDataFlowWindow,
  COLOR_REGISTRY_KEYS,
  useColorResolver,
} from '@quent/hooks';
import { MAX_TIMELINE_BINS, cn } from '@quent/utils';
import {
  computeNodeColoring,
  computeEdgeWidthConfig,
  computeEdgeColoring,
} from '@quent/components';
import { DataText, getAllPlanNodes } from '@quent/components';
import { readPanelSize, writePanelSize } from '@/hooks/usePanelLayout';
import { useQuerySchema } from '@/contexts/QuerySchemaContext';
import { useQuerySchemaSettled } from '@/contexts/QuerySchemaGate';
import { useQuerySchemaWarning } from '@/hooks/useQuerySchemaWarning';
import { useTheme, THEME_DARK } from '@/contexts/ThemeContext';

// Keep the visualization dependencies out of the initial query-page chunk.
const DAGChart = lazy(() => import('@quent/components').then(mod => ({ default: mod.DAGChart })));

const OPERATOR_DETAILS_COLLAPSED_HEIGHT = 32;
const OPERATOR_DETAILS_DEFAULT_HEIGHT = 224;
const OPERATOR_DETAILS_HEIGHT_KEY = 'query-plan-operator-details-height';

const DAG_PANEL = { SELECTION: 'selection', SETTINGS: 'settings' } as const;
type DagPanel = (typeof DAG_PANEL)[keyof typeof DAG_PANEL];

export function QueryPlan({ queryId, engineId }: { queryId: string; engineId: string }) {
  const { theme } = useTheme();
  const { fsmStateNames, error: schemaError, isReady: schemaReady } = useQuerySchema();
  const schemaSettled = useQuerySchemaSettled();
  const dataFlowEnabled = useDataFlowEnabled();
  const isDark = theme === THEME_DARK;
  const planId = useSelectedPlanId();
  const setPlanId = useSetSelectedPlanId();
  const setHoveredWorkerId = useSetHoveredWorkerId();
  const selectedOperatorIds = useSelectedOperatorIds();
  const [openDagPanel, setOpenDagPanel] = useState<DagPanel | null>(null);
  const [operatorDetailsExpanded, setOperatorDetailsExpanded] = useState(false);
  const operatorDetailsPanelRef = useRef<PanelImperativeHandle | null>(null);
  const operatorDetailsExpandedHeightRef = useRef(
    readPanelSize(OPERATOR_DETAILS_HEIGHT_KEY, OPERATOR_DETAILS_DEFAULT_HEIGHT)
  );
  const {
    data: queryBundle,
    isLoading: queryBundleLoading,
    error: queryBundleError,
  } = useQueryBundle({ engineId, queryId });
  const selectedOperatorCountsByPlan = useMemo(
    () =>
      queryBundle
        ? getSelectedOperatorCountsByPlan(queryBundle, selectedOperatorIds)
        : new Map<string, number>(),
    [queryBundle, selectedOperatorIds]
  );

  const { dagData, treeData, error: dagError } = useQueryPlanVisualization(queryBundle, planId);
  const operators = useMemo(
    () => Object.values(queryBundle?.entities.operators ?? {}),
    [queryBundle?.entities.operators]
  );

  // Data-flow overlay: fetch the categorical timeline for the current zoom
  // window (fallback: full query duration) and sync it into the data-flow
  // atoms. The first response doubles as the feature probe — `null` (HTTP
  // 501, analyzer without data-flow support) or an empty result hides the
  // playhead, bars, controls, and legend entries.
  const debouncedZoomRange = useDebouncedZoomRange();
  const dataFlowWindow = resolveDataFlowWindow(debouncedZoomRange, queryBundle?.duration_s ?? 0);
  const { data: dataFlowResponse } = useDataFlow(
    {
      engineId,
      queryId,
      config: {
        num_bins: MAX_TIMELINE_BINS,
        start: dataFlowWindow.start,
        end: dataFlowWindow.end,
      },
    },
    { enabled: !!queryBundle && dataFlowWindow.end > dataFlowWindow.start }
  );
  const dataFlowDimensionKeys = useMemo(
    () => dataFlowResponse?.decl.dimension_keys.map(({ key }) => key) ?? [],
    [dataFlowResponse]
  );
  const flowType = dataFlowResponse?.decl.entity_type_name;
  const showStateOrderFallback =
    dataFlowEnabled &&
    isDataFlowAvailable(dataFlowResponse) &&
    (schemaError !== null ||
      (schemaReady && flowType !== undefined && !fsmStateNames.has(flowType)));
  useQuerySchemaWarning(queryBundle, 'stateOrder', showStateOrderFallback);
  useColorResolver(COLOR_REGISTRY_KEYS.DATA_FLOW_DIMENSIONS, dataFlowDimensionKeys);
  // Wait for the schema so state colors and order are not applied twice.
  useDataFlowSync({
    response: schemaSettled ? dataFlowResponse : undefined,
    fsmStateNames,
    quantitySpecs: queryBundle?.quantity_specs,
  });

  useDagNodeColoring(dagData.nodes, computeNodeColoring);
  useDagEdgeWidthConfig(dagData.edges, computeEdgeWidthConfig);
  useDagEdgeColoring(dagData.edges, computeEdgeColoring);
  const operatorStatFields = useOperatorStatFields(dagData.nodes);
  const portStatFields = usePortStatFields(dagData.edges);
  // Rules cover every plan in the query, so switching plans never changes what they match.
  const allPlanNodes = useMemo(() => {
    try {
      return queryBundle ? getAllPlanNodes(queryBundle) : [];
    } catch (error) {
      console.error('Error collecting nodes from all plans:', error);
      return [];
    }
  }, [queryBundle]);
  const { operators: ruleOperators, selectedNodeCount } = useOperatorRuleSelection(
    allPlanNodes,
    dagData.nodes
  );
  const ruleStatFields = useOperatorStatFields(allPlanNodes);

  const handlePlanSelect = (item: QueryPlanDataItem) => setPlanId(item.id);
  const closeDagPanel = useCallback(() => setOpenDagPanel(null), []);
  const handleDagPanelOpenChange = (panel: DagPanel) => (open: boolean) =>
    setOpenDagPanel(open ? panel : null);

  useEffect(() => {
    const panel = operatorDetailsPanelRef.current;
    if (operatorDetailsExpanded) {
      panel?.expand();
      panel?.resize(operatorDetailsExpandedHeightRef.current);
    } else {
      panel?.collapse();
    }
  }, [operatorDetailsExpanded]);

  // handle loading and error states
  if (queryBundleLoading) {
    return (
      <div className="relative h-full w-full">
        <LoadingOverlay label="Loading query plan…" />
      </div>
    );
  }

  const errorMessage = queryBundleError
    ? `Failed to load query plan: ${queryBundleError instanceof Error ? queryBundleError.message : 'Unknown error'}`
    : dagError
      ? `Failed to generate query plan visualization: ${dagError.message}`
      : null;

  if (errorMessage) {
    return (
      <div className="w-full flex flex-col h-full">
        <div className="flex justify-center items-center h-full text-destructive">
          {errorMessage}
        </div>
      </div>
    );
  }

  if (!queryBundle || !planId) {
    return null;
  }

  const singleQueryPlan = treeData.length === 1 && !treeData[0]?.children;

  const getPlanItemTitle = (item: QueryPlanDataItem) => {
    const hasChildren = !!item.children?.length;
    const primary = singleQueryPlan
      ? `Query: ${item.queryId ?? item.id}`
      : hasChildren
        ? (item.planType ?? item.name)
        : [item.planType, item.id].filter(Boolean).join(': ');
    const lines = [primary];
    const selectedOperatorCount = selectedOperatorCountsByPlan.get(item.id) ?? 0;
    if (selectedOperatorCount > 0) {
      lines.push(
        `${selectedOperatorCount} operator${selectedOperatorCount === 1 ? '' : 's'} selected`
      );
    }
    if (item.workerId) {
      lines.push(`Worker: ${item.workerId}`);
    }
    if (hasChildren) {
      lines.push(`ID: ${item.id}`);
    }
    return lines.join('\n');
  };

  const renderPlanItem = (item: QueryPlanDataItem, hasChildren: boolean, compact = false) => {
    const selectedOperatorCount = selectedOperatorCountsByPlan.get(item.id) ?? 0;
    const selectedOperatorLabel = `${selectedOperatorCount} operator${
      selectedOperatorCount === 1 ? '' : 's'
    } selected`;

    return (
      <div
        className={cn('flex w-full min-w-0 flex-col items-start overflow-hidden pl-1', {
          'py-0.5': !compact,
        })}
      >
        <div className="flex w-full min-w-0 items-center gap-1.5">
          {singleQueryPlan ? (
            <span className="block min-w-0 shrink truncate text-xs">
              Query: <DataText>{item.queryId}</DataText>
            </span>
          ) : (
            <span className="block min-w-0 shrink truncate text-xs">
              <DataText className="capitalize">{item.planType}</DataText>
              {!hasChildren && (
                <span>
                  : <DataText>{item.id}</DataText>
                </span>
              )}
            </span>
          )}
          {selectedOperatorCount > 0 && (
            <Badge
              variant="secondary"
              className="h-4 min-w-4 shrink-0 rounded-full px-1 py-0 text-[10px] leading-none"
              aria-label={selectedOperatorLabel}
              title={selectedOperatorLabel}
            >
              {selectedOperatorCount}
            </Badge>
          )}
        </div>
        {item.workerId && (
          <span className="block w-full truncate text-xs text-muted-foreground">
            <DataText>Worker: {item.workerName ?? item.workerId}</DataText>
          </span>
        )}
        {hasChildren && (
          <span className="block w-full truncate text-left text-xs text-muted-foreground capitalize">
            <DataText>{`ID: ${item.id}`}</DataText>
          </span>
        )}
      </div>
    );
  };

  return (
    <div className="w-full flex flex-col h-full">
      {/* my-2px lines it up with timeline rows */}
      <section className="my-[2px] flex min-w-0 shrink-0 items-center gap-1.5 overflow-hidden border-b px-1.5 py-2.5">
        <TreeSelect<QueryPlanDataItem>
          data={treeData}
          value={planId}
          onValueChange={handlePlanSelect}
          onItemHover={item => setHoveredWorkerId(item?.workerId ?? null)}
          ariaLabel="Query plan"
          title="Query Plan"
          getItemTitle={getPlanItemTitle}
          collapsible={false}
          renderItem={({ item, hasChildren }) => renderPlanItem(item, hasChildren, true)}
          renderValue={item => renderPlanItem(item, !!item.children?.length)}
          triggerClassName="overflow-hidden"
          contentClassName={`min-w-64 ${thinScrollbarClass}`}
        />
        <DAGSelectionPopover
          operators={ruleOperators}
          operatorStatFields={ruleStatFields}
          selectedNodeCount={selectedNodeCount}
          open={openDagPanel === DAG_PANEL.SELECTION}
          onOpenChange={handleDagPanelOpenChange(DAG_PANEL.SELECTION)}
        />
        <DAGSettingsPopover
          operatorStatFields={operatorStatFields}
          portStatFields={portStatFields}
          isDark={isDark}
          open={openDagPanel === DAG_PANEL.SETTINGS}
          onOpenChange={handleDagPanelOpenChange(DAG_PANEL.SETTINGS)}
        />
      </section>

      <ResizablePanelGroup orientation="vertical" className="min-h-0 flex-1">
        <ResizablePanel id="query-plan-dag" minSize="25%">
          <div className="flex h-full min-h-0 flex-col overflow-hidden">
            <div className="flex-1 min-h-0">
              <Suspense
                fallback={
                  <div className="relative h-full">
                    <LoadingOverlay />
                  </div>
                }
              >
                <DAGChart
                  data={dagData}
                  height="100%"
                  isDark={isDark}
                  operators={operators}
                  onBackgroundClick={closeDagPanel}
                />
              </Suspense>
            </div>
            <DagPlayhead />
          </div>
        </ResizablePanel>
        <ResizableHandle
          withHandle={operatorDetailsExpanded}
          disabled={!operatorDetailsExpanded}
          className={operatorDetailsExpanded ? undefined : 'opacity-0'}
        />
        <ResizablePanel
          id="operator-details"
          panelRef={operatorDetailsPanelRef}
          defaultSize={OPERATOR_DETAILS_COLLAPSED_HEIGHT}
          minSize={96}
          collapsible
          collapsedSize={OPERATOR_DETAILS_COLLAPSED_HEIGHT}
          groupResizeBehavior="preserve-pixel-size"
          className="min-h-0 overflow-hidden"
          onResize={size => {
            if (operatorDetailsExpanded && size.inPixels > OPERATOR_DETAILS_COLLAPSED_HEIGHT) {
              operatorDetailsExpandedHeightRef.current = size.inPixels;
              writePanelSize(OPERATOR_DETAILS_HEIGHT_KEY, size.inPixels);
            }
          }}
        >
          <DAGNodeInfoPanel
            quantitySpecs={queryBundle.quantity_specs}
            operators={operators}
            fillHeight
            onExpandedChange={setOperatorDetailsExpanded}
          />
        </ResizablePanel>
      </ResizablePanelGroup>
    </div>
  );
}
