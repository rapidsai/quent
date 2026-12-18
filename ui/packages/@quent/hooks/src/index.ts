// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

// Provider — wraps QueryClientProvider + JotaiProvider in one component
export { QuentProvider } from './QuentProvider';
export type { QuentProviderProps } from './QuentProvider';

// Query-scoped deterministic color registries
export {
  COLOR_REGISTRY_KEYS,
  ColorRegistryProvider,
  useColorResolver,
} from './colors/colorRegistry';
export type { ColorRegistry, ColorRegistryKey } from './colors/colorRegistry';

// DAG hooks
export { useSelectedOperatorIds } from './dag/useSelectedOperatorIds';
export { useOperatorSelection, useOperatorSelectionActions } from './dag/useOperatorSelection';
export { useDisplayedOperatorDetails } from './dag/useOperatorDetails';
export { useClearDagDetailAttention, useDagDetailAttention } from './dag/useDagDetailAttention';
export {
  useHydrateSelectedPlanId,
  useSelectedPlanId,
  useSetSelectedPlanId,
} from './dag/useSelectedPlanId';
export { useHoveredWorkerId, useSetHoveredWorkerId } from './dag/useHoveredWorkerId';
export { useOperatorRule, useRuleSelectedNodeIds } from './dag/useOperatorRule';
export {
  EMPTY_OPERATOR_RULE,
  STAT_CONDITION_MODE,
  isOperatorRuleEmpty,
  isStatConditionMode,
  matchOperatorRule,
} from './dag/operatorRule';
export type {
  OperatorRule,
  OperatorRuleMatch,
  RuleOperator,
  StatCondition,
  StatConditionMode,
} from './dag/operatorRule';
export { planRuleSelectionChanges } from './dag/ruleSelectionPlan';
export { canRuleAddSelection } from './dag/operatorSelection';

// Timeline hooks
export {
  useTimelineData,
  useReturnedTimelineNumBins,
  useReturnedTimelineIsStale,
  useZeroUtilizationResourceIds,
  useZoomRange,
  useGetZoomRange,
  useReadZoomRange,
  useSetZoomRange,
  useDebouncedZoomRange,
  useSetDebouncedZoomRange,
  useLongEntityDensity,
  useSetLongEntityDensity,
  useShowNestedChartRows,
  useSetShowNestedChartRows,
  useTimelineHover,
  useSetTimelineHover,
  useTimelinePointerRatio,
  useTimelinePointerPublisher,
  useStartTimeMs,
  useSetStartTimeMs,
  useBulkInitialized,
  useSetBulkInitialized,
  useVisibleEntries,
  useSetVisibleEntries,
  useHydrateTimelineAtoms,
} from './timeline/useTimelineAtoms';

// Timeline cache key helpers (consumers need these to address per-item data)
export {
  LONG_ENTITY_DENSITIES,
  LONG_ENTITY_DENSITY_DEFAULT,
  showNestedChartRowsAtom,
  timelineCacheKey,
} from './atoms/timeline';
export type { LongEntityDensity, TimelineCacheParams, TimelineHoverState } from './atoms/timeline';
export { bulkEntryId, isTimelineUtilizationAllZero } from './timeline/timeline.utils';

// Complex timeline hooks
export { useBulkTimelines } from './timeline/useBulkTimelines';
export type { TreeNode } from './timeline/useBulkTimelines';
export {
  useBulkTimelineFetch,
  applyBulkTimelineResponse,
  buildMergedBulkEntries,
} from './timeline/useBulkTimelineFetch';
export type { BulkTimelineIdMeta, MergedBulkEntries } from './timeline/useBulkTimelineFetch';

// Highlighted items hook
export { useHighlightedItemIds } from './timeline/useHighlightedItemIds';

// DAG controls hooks (computation functions injected to avoid circular dep with @quent/components)
export {
  useDagNodeColoring,
  useDagEdgeWidthConfig,
  useDagEdgeColoring,
  useOperatorStatFields,
  usePortStatFields,
} from './dag/useDagControls';

// DAG node coloring hook (accepts isDark instead of useTheme for decoupling)
export { useNodeColoring } from './dag/useNodeColoring';

// DAG control selector hooks (wrapping private atoms per HOOKS-02)
export {
  useSelectedColorField,
  useNodeColoringValue,
  useSetNodeColoring,
  useNodeColorPalette,
  useSelectedEdgeWidthField,
  useEdgeWidthConfig,
  useSelectedEdgeColorField,
  useEdgeColoring,
  useEdgeColorPalette,
  useSelectedNodeLabelField,
  useSelectedDagLayoutDirection,
  useSelectedScaleType,
  useSelectedOperatorsData,
  useHighlightedNodeIds,
  useSetHighlightedNodeIds,
  useHoveredStat,
  useSetHoveredStat,
} from './dag/dagControlSelectors';
export type { HoveredStatInfo, HighlightedNodeIdsState } from './atoms/dagControls';
export { resolveHoveredStatValue } from './dag/hoveredStatValue';
export type { SelectedOperatorData, SelectedOperatorGroupData } from '@quent/utils';

// Data-flow overlay hooks (HOOKS-02: selector hooks over private atoms)
export {
  useDataFlowEnabled,
  useSetDataFlowEnabled,
  usePlayheadTimeS,
  useSetPlayheadTimeS,
  useSelectedDataFlowMeasure,
  useSetSelectedDataFlowMeasure,
  useDataFlowLabelMeasure,
  useSetDataFlowLabelMeasure,
  useDataFlowSelectedDimensions,
  useSetDataFlowSelectedDimensions,
  useDataFlowMeta,
  useDataFlowFrame,
  useDataFlowIsPlaying,
  useSetDataFlowIsPlaying,
  usePlayheadLineTimeMs,
  useSetPlayheadLineTimeMs,
} from './dataFlow/dataFlowSelectors';
export { useDataFlowSync } from './dataFlow/useDataFlowSync';
export {
  normalizeDataFlowResponse,
  isDataFlowAvailable,
  resolveDataFlowWindow,
  resolveDataFlowMeasure,
  resolveDataFlowLabelMeasure,
  resolveDataFlowDimensions,
  aggregateDataFlowOperatorFrames,
  formatDataFlowValue,
  formatDataFlowValueCompact,
  fitDataFlowSegmentLabel,
} from './dataFlow/dataFlow.utils';
export type {
  DataFlowBinConfig,
  DataFlowMeta,
  DataFlowFrame,
  DataFlowOperatorFrame,
} from './dataFlow/dataFlow.utils';

// Utility hooks
export { useDeferredReady } from './dag/useDeferredReady';

export { useSerializableViewState } from './viewState/useSerializableViewState';
export type {
  HydratableViewState,
  SerializableDagControls,
  SerializableDataFlowState,
  SerializableOperatorTableState,
  SerializableTimelineState,
  SerializableViewState,
} from './viewState/useSerializableViewState';

// Pivot-table hooks
export { useColumnDragDrop } from './pivot-table/useColumnDragDrop';
export type { DropPosition } from './pivot-table/useColumnDragDrop';
export { useStatGroupTableControls } from './pivot-table/useStatGroupTableControls';
export type { AggMode } from './atoms/pivotTable';

export {
  useInspectedPipes,
  useAddInspectedPipe,
  useToggleInspectedPipe,
  useClearInspectedPipes,
  useSyncDisplayedPipes,
  useDisplayedPipes,
  useInspectedPipeNodes,
  useHoveredPipeId,
  useSetHoveredPipeId,
} from './dag/usePipeInspection';
