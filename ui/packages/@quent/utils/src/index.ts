// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

// Utilities
export { cn } from './cn';
export {
  clamp,
  logScaleValueAt,
  normalizeLinearScale,
  normalizeLogScale,
  normalizeLogScale as normalizeEdgeWidth,
} from './math';
export { parseJsonWithBigInt } from './parseJsonWithBigInt';
export { getFsmTypeName, getResourceTypeName } from './timeline';
export { workerDisplayName } from './worker';
export {
  ALL_FSMS,
  resolveResourceFsmType,
  resourceFsmChoices,
  type CapacityDecl,
} from './resource';

// Color utilities
export {
  COLOR_PALETTES,
  normalizeDeterministicColorKey,
  getDeterministicColor,
  getDeterministicColorFromPalette,
  buildDeterministicColorMap,
  extendDeterministicColorMap,
  createDeterministicColorResolver,
  withOpacity,
  BLACK,
  WHITE,
  isLightColor,
  CONTINUOUS_PALETTES,
  continuousColor,
  getLegendGradientStops,
} from './colors';
export type {
  ColorPalette,
  PaletteTheme,
  ContinuousPaletteName,
  DeterministicColorKey,
  DeterministicColorResolver,
} from './colors';
export {
  COLOR_REGISTRY_KEYS,
  createColorRegistry,
  createColorRegistryEntry,
  createRegistryColorResolver,
  getColorRegistryPalettes,
} from './colorRegistry';
export type {
  ColorMap,
  ColorRegistry,
  ColorRegistryEntry,
  ColorRegistryKey,
  ColorRegistryPalettes,
  ColorRegistryValue,
  ColorResolver,
} from './colorRegistry';

// Formatter utilities
export {
  formatDuration,
  formatDurationForWindow,
  formatDurationForAxisInterval,
  formatQuantity,
  formatQuantityCompact,
  formatCompactWithPrefix,
  formatBytes,
  formatNumber,
  formatAttributeValue,
  unwrapTaggedValue,
  inferFieldFormatter,
  formatStatWithQuantity,
  isNumericValue,
  isBytesStat,
  bigintToChartNumber,
} from './formatters';

// Rust-generated TypeScript types
export * from './types/index';

// Timeline types and constants
export type { ZoomRange } from './types/ZoomRange';
export const MAX_TIMELINE_BINS = 200;

// Entity types (from ui/src/types.ts)
export { EntityTypeKey, unpackEntityRef } from './entityTypes';
export type { EntityTypeValue, SingleEntity, EntityRefKey, EntityRefParts } from './entityTypes';

// DAG coloring types (shared between @quent/hooks and @quent/components)
export { NODE_LABEL_FIELD, DAG_LAYOUT_DIRECTION, SCALE_TYPE } from './dagTypes';
export { computeScaleRange, normalizeScaleValue, scaleColor, scaleMidpoint } from './scale';
export type { ScaleRange } from './scale';
export type {
  ContinuousNodeColoring,
  CategoricalNodeColoring,
  NodeColoring,
  EdgeWidthConfig,
  ContinuousEdgeColoring,
  CategoricalEdgeColoring,
  EdgeColoring,
  NodeLabelField,
  DagLayoutDirection,
  ScaleType,
  StatValue,
  DAGNode,
  DAGEdge,
  DAGStatisticSet,
} from './dagTypes';

// Operator selection types
export type {
  OperatorSelection,
  OperatorSelectionInput,
  OperatorSelectionState,
  SelectedOperatorData,
  SelectedOperatorGroupData,
} from './operatorTypes';
export {
  operatorLocationDescription,
  operatorPlanLabel,
  operatorWorkerLabel,
} from './operatorTypes';
export {
  buildRelatedOperatorIdsById,
  resolveOperatorSelectionCandidates,
  resolveSelectedOperatorSelections,
  resolveOperatorSelections,
  toggleOperatorSelection,
} from './operatorHierarchy';

export { AGG_MODES } from './aggMode';
export type { AggMode } from './aggMode';
export { aggregateNumericValues, aggregateToNumber, getAggregateValue } from './statAggregation';
export type { NumericAggregates } from './statAggregation';

// Operator timeline row ID utilities
export const OPERATOR_TIMELINE_ROW_TYPE = 'operator-timeline';
const OPERATOR_TIMELINE_ROW_ID_PREFIX = '__operator_timeline__';
export function operatorTimelineRowId(workerId: string): string {
  return `${OPERATOR_TIMELINE_ROW_ID_PREFIX}${workerId}`;
}
export function workerIdFromOperatorTimelineRowId(id: string): string | null {
  return id.startsWith(OPERATOR_TIMELINE_ROW_ID_PREFIX)
    ? id.slice(OPERATOR_TIMELINE_ROW_ID_PREFIX.length)
    : null;
}

export { isStatStruct } from './dagTypes';
export type { Statistic, StatStruct } from './dagTypes';

export {
  buildStatisticFieldPresentations,
  flattenStatistics,
  statisticFieldId,
  statisticFieldLabel,
  statisticFieldName,
} from './statisticFields';
export type {
  StatisticField,
  StatisticFieldPath,
  StatisticFieldPresentation,
} from './statisticFields';

// Long-entities row ID utilities
export const LONG_ENTITIES_ROW_TYPE = 'long-entities';
const LONG_ENTITIES_ROW_ID_PREFIX = '__long_entities__';
export function longEntitiesRowId(resourceId: string): string {
  return `${LONG_ENTITIES_ROW_ID_PREFIX}${resourceId}`;
}
export function resourceIdFromLongEntitiesRowId(id: string): string | null {
  return id.startsWith(LONG_ENTITIES_ROW_ID_PREFIX)
    ? id.slice(LONG_ENTITIES_ROW_ID_PREFIX.length)
    : null;
}

export type { PipeRef } from './dagTypes';
export { isSamePipe } from './pipeRef';
