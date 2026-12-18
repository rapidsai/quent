// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { z } from 'zod';
import {
  CONTINUOUS_PALETTES,
  DAG_LAYOUT_DIRECTION,
  SCALE_TYPE,
  NODE_LABEL_FIELD,
  AGG_MODES,
} from '@quent/utils';
import { STAT_CONDITION_MODE } from '@quent/hooks';
import { MAX_PAGE_SIZE } from '@/components/entities-table/utils';
import { OPERATOR_TABLE_INDEX_ORDER } from '@/components/operator-table/types';
import { MAX_RESOURCE_FILTER_QUERY_LENGTH } from '@/features/resource-filter/resourceFilter';

export const MAX_ENCODED_STATE_LENGTH = 32 * 1024;
// Saved state never goes into a URL. It is bounded by the decompression limit instead.
export const MAX_STORED_STATE_LENGTH = 128 * 1024;
export const MAX_EXPANDED_RESOURCE_IDS = 500;
export const MAX_SELECTED_NODE_IDS = 500;
export const MAX_PINNED_ROW_IDS = 500;
export const MAX_RESOURCE_OVERRIDES = 50;
export const MAX_VISIBLE_STATS = 100;
export const MAX_TABLE_SORTS = 5;
export const MAX_NVTX_CATEGORIES = 50;
export const MAX_RULE_FACET_VALUES = 50;
export const MAX_RULE_STAT_CONDITIONS = 20;

const MAX_V1_EXPANDED_RESOURCE_IDS = 100;
const MAX_ID_LENGTH = 128;
const MAX_NAME_LENGTH = 256;

function limitMessage(subject: string, maximum: number): string {
  return `Shared links support at most ${maximum} ${subject}.`;
}

const IdSchema = z
  .string()
  .min(1)
  .max(MAX_ID_LENGTH, `Shared-link identifiers cannot exceed ${MAX_ID_LENGTH} characters.`);
const NameSchema = z
  .string()
  .min(1)
  .max(MAX_NAME_LENGTH, `Shared-link names cannot exceed ${MAX_NAME_LENGTH} characters.`);

function uniqueSorted(values: string[]): string[] {
  return [...new Set(values)].sort();
}

function uniqueInOrder<T>(values: T[]): T[] {
  return [...new Set(values)];
}

function canonicalSelections<T extends { rowId: string }>(values: T[]): T[] {
  return [...new Map(values.map(value => [value.rowId, value])).values()].sort((a, b) =>
    a.rowId.localeCompare(b.rowId)
  );
}

function enumKeys<T extends Record<string, unknown>>(
  obj: T
): [keyof T & string, ...(keyof T & string)[]] {
  return Object.keys(obj) as [keyof T & string, ...(keyof T & string)[]];
}

export const ZoomRangeSchema = z
  .object({
    start: z.number().finite().nonnegative(),
    end: z.number().finite().positive(),
  })
  .refine(range => range.end > range.start, {
    message: 'Zoom range end must be greater than start',
  });

export const ViewStateV1Schema = z
  .object({
    zoomRange: ZoomRangeSchema,
    expandedResourceIds: z
      .array(
        z
          .string()
          .min(1)
          .max(1024, 'Legacy shared-link resource identifiers cannot exceed 1,024 characters.')
      )
      .max(
        MAX_V1_EXPANDED_RESOURCE_IDS,
        limitMessage('expanded resources', MAX_V1_EXPANDED_RESOURCE_IDS)
      )
      .transform(ids => [...new Set(ids)].sort())
      .optional(),
  })
  .strip();

export type ViewStateV1 = z.infer<typeof ViewStateV1Schema>;

const RouteSchema = z
  .object({
    engineId: IdSchema,
    queryId: IdSchema,
    tab: z.enum(['timeline', 'operators']),
  })
  .strip();

const RouteV3Schema = z
  .object({
    engineId: IdSchema,
    queryId: IdSchema,
    tab: z.enum(['timeline', 'operators', 'entities']),
  })
  .strip();

const TimelineV2Schema = z.object({ zoomRange: ZoomRangeSchema }).strip();

const TimelineSchema = z
  .object({
    zoomRange: ZoomRangeSchema.optional(),
    longEntityDensity: z
      .union([z.literal(1), z.literal(2), z.literal(3), z.literal(4), z.literal(5)])
      .optional(),
    selectedEntityId: IdSchema.optional(),
  })
  .strip();

const RuleStatConditionSchema = z
  .object({
    field: NameSchema,
    mode: z.enum(STAT_CONDITION_MODE),
    value: z.number().finite(),
  })
  .strip();

const ruleFacetValues = (subject: string) =>
  z
    .array(NameSchema)
    .max(MAX_RULE_FACET_VALUES, limitMessage(subject, MAX_RULE_FACET_VALUES))
    .transform(uniqueSorted);

/** The active Selection rule: names and numbers only, never operator ids. */
const OperatorRuleSchema = z
  .object({
    search: z
      .string()
      .max(MAX_NAME_LENGTH, `Shared-link names cannot exceed ${MAX_NAME_LENGTH} characters.`),
    typeNames: ruleFacetValues('rule operator types'),
    plans: ruleFacetValues('rule plans'),
    workers: ruleFacetValues('rule workers'),
    statConditions: z
      .array(RuleStatConditionSchema)
      .max(MAX_RULE_STAT_CONDITIONS, limitMessage('rule conditions', MAX_RULE_STAT_CONDITIONS)),
  })
  .strip();

const SelectionSchema = z
  .object({
    planId: IdSchema.optional(),
    pipes: z
      .array(z.object({ sourcePortId: IdSchema, targetPortId: IdSchema }).strip())
      .max(MAX_SELECTED_NODE_IDS, limitMessage('inspected pipes', MAX_SELECTED_NODE_IDS))
      .optional(),
    operatorNodeIds: z
      .array(IdSchema)
      .max(MAX_SELECTED_NODE_IDS, limitMessage('selected operators', MAX_SELECTED_NODE_IDS))
      .transform(uniqueSorted)
      .optional(),
    rule: OperatorRuleSchema.optional(),
    ruleNodeIds: z
      .array(IdSchema)
      .max(MAX_SELECTED_NODE_IDS, limitMessage('rule-selected nodes', MAX_SELECTED_NODE_IDS))
      .transform(uniqueSorted)
      .optional(),
    operatorDetailsNodeIds: z
      .array(IdSchema)
      .max(MAX_SELECTED_NODE_IDS, limitMessage('legacy operator details', MAX_SELECTED_NODE_IDS))
      .transform(uniqueSorted)
      .optional(),
  })
  .strip()
  .transform(({ operatorNodeIds, operatorDetailsNodeIds, ...selection }, context) => {
    const mergedOperatorNodeIds = uniqueSorted([
      ...(operatorNodeIds ?? []),
      ...(operatorDetailsNodeIds ?? []),
    ]);
    if (mergedOperatorNodeIds.length > MAX_SELECTED_NODE_IDS) {
      context.addIssue({
        code: 'custom',
        path: ['operatorNodeIds'],
        message: limitMessage('selected operators', MAX_SELECTED_NODE_IDS),
      });
      return z.NEVER;
    }
    return {
      ...selection,
      ...(mergedOperatorNodeIds.length > 0 ? { operatorNodeIds: mergedOperatorNodeIds } : {}),
    };
  });

const ResourceSelectionSchema = z
  .object({
    rowId: IdSchema,
    resourceType: NameSchema,
  })
  .strip();

const FsmSelectionSchema = z
  .object({
    rowId: IdSchema,
    fsmType: NameSchema.nullable(),
  })
  .strip();

const NvtxSelectionSchema = z
  .object({
    domainId: IdSchema.optional(),
    categories: z
      .array(z.object({ domainId: IdSchema, categoryId: IdSchema }).strip())
      .max(MAX_NVTX_CATEGORIES, limitMessage('selected NVTX categories', MAX_NVTX_CATEGORIES))
      .optional(),
  })
  .strip();

const ResourceFilterSchema = z
  .object({
    search: z
      .string()
      .trim()
      .min(1)
      .max(
        MAX_RESOURCE_FILTER_QUERY_LENGTH,
        `Shared-link resource searches cannot exceed ${MAX_RESOURCE_FILTER_QUERY_LENGTH} characters.`
      )
      .optional(),
    resourceTypes: z
      .array(NameSchema)
      .max(MAX_RESOURCE_OVERRIDES, limitMessage('resource type filters', MAX_RESOURCE_OVERRIDES))
      .transform(uniqueSorted)
      .optional(),
    fsmTypes: z
      .array(NameSchema)
      .max(MAX_RESOURCE_OVERRIDES, limitMessage('FSM type filters', MAX_RESOURCE_OVERRIDES))
      .transform(uniqueSorted)
      .optional(),
    showOthers: z.boolean().optional(),
  })
  .strip();

const ResourceTreeSchema = z
  .object({
    expandedRowIds: z
      .array(IdSchema)
      .max(MAX_EXPANDED_RESOURCE_IDS, limitMessage('expanded resources', MAX_EXPANDED_RESOURCE_IDS))
      .transform(uniqueSorted)
      .optional(),
    collapsedRowIds: z
      .array(IdSchema)
      .max(
        MAX_EXPANDED_RESOURCE_IDS,
        limitMessage('collapsed resources', MAX_EXPANDED_RESOURCE_IDS)
      )
      .transform(uniqueSorted)
      .optional(),
    pinnedRowIds: z
      .array(IdSchema)
      .max(MAX_PINNED_ROW_IDS, limitMessage('pinned rows', MAX_PINNED_ROW_IDS))
      .transform(uniqueInOrder)
      .optional(),
    pinnedRowsCollapsed: z.literal(true).optional(),
    pinnedRowsPanelSize: z.number().positive().max(10_000).optional(),
    nvtxSelection: NvtxSelectionSchema.optional(),
    showNestedChartRows: z.boolean().optional(),
    rootResourceType: NameSchema.optional(),
    resourceFilter: ResourceFilterSchema.optional(),
    resourceTypeSelections: z
      .array(ResourceSelectionSchema)
      .max(MAX_RESOURCE_OVERRIDES, limitMessage('resource type overrides', MAX_RESOURCE_OVERRIDES))
      .transform(canonicalSelections)
      .optional(),
    fsmSelections: z
      .array(FsmSelectionSchema)
      .max(MAX_RESOURCE_OVERRIDES, limitMessage('FSM type overrides', MAX_RESOURCE_OVERRIDES))
      .transform(canonicalSelections)
      .optional(),
  })
  .strip();

const ContinuousPaletteSchema = z.enum(enumKeys(CONTINUOUS_PALETTES));
const StatisticFieldSchema = z.string().min(1);

const DagControlsSchema = z
  .object({
    nodeColorField: StatisticFieldSchema.optional(),
    nodeColorPalette: ContinuousPaletteSchema.optional(),
    edgeWidthField: StatisticFieldSchema.optional(),
    edgeColorField: StatisticFieldSchema.optional(),
    edgeColorPalette: ContinuousPaletteSchema.optional(),
    nodeLabelField: z.enum(NODE_LABEL_FIELD).optional(),
    layoutDirection: z.enum(DAG_LAYOUT_DIRECTION).optional(),
    scaleType: z.enum(SCALE_TYPE).optional(),
  })
  .strip();

const DataFlowSchema = z
  .object({
    enabled: z.boolean().optional(),
    measure: NameSchema.optional(),
    labelMeasure: NameSchema.optional(),
    dimensions: z
      .array(NameSchema)
      .min(1)
      .max(32, limitMessage('data-flow dimensions', 32))
      .transform(uniqueSorted)
      .optional(),
    playheadS: z.number().finite().nonnegative().optional(),
  })
  .strip();

export const OperatorGroupSchema = z.enum(OPERATOR_TABLE_INDEX_ORDER);

const OperatorTableSchema = z
  .object({
    groupingOrder: z
      .array(OperatorGroupSchema)
      .max(
        OperatorGroupSchema.options.length,
        limitMessage('operator table grouping fields', OperatorGroupSchema.options.length)
      )
      .transform(uniqueInOrder)
      .optional(),
    enabledGroups: z
      .array(OperatorGroupSchema)
      .max(
        OperatorGroupSchema.options.length,
        limitMessage('enabled operator table groups', OperatorGroupSchema.options.length)
      )
      .transform(uniqueInOrder)
      .optional(),
    visibleStats: z
      .array(NameSchema)
      .max(MAX_VISIBLE_STATS, limitMessage('visible operator statistics', MAX_VISIBLE_STATS))
      .transform(uniqueInOrder)
      .optional(),
    aggregation: z.enum(AGG_MODES).optional(),
    sort: z
      .array(
        z
          .object({
            id: NameSchema,
            desc: z.boolean(),
          })
          .strip()
      )
      .max(MAX_TABLE_SORTS, limitMessage('operator table sort fields', MAX_TABLE_SORTS))
      .optional(),
  })
  .strip();

const EntityWindowSchema = z
  .object({
    start: z.number().finite().nonnegative(),
    end: z.number().finite().nonnegative(),
  })
  .refine(window => window.end >= window.start, {
    message: 'Entity window end must not precede its start',
  });

const EntitiesSchema = z
  .object({
    entityType: NameSchema.optional(),
    resourceId: IdSchema.optional(),
    minUsageS: z.number().finite().nonnegative().optional(),
    window: EntityWindowSchema.optional(),
    sortDir: z.enum(['Asc', 'Desc']).optional(),
    pageSize: z
      .number()
      .int()
      .min(1)
      .max(MAX_PAGE_SIZE, `Shared links support entity page sizes up to ${MAX_PAGE_SIZE}.`)
      .optional(),
    page: z
      .number()
      .int()
      .nonnegative()
      .max(1_000_000, 'Shared links support entity page numbers up to 1,000,000.')
      .optional(),
    selectedEntityId: IdSchema.optional(),
  })
  .strip();

export const ViewStateV2Schema = z
  .object({
    route: RouteSchema,
    timeline: TimelineV2Schema,
    selection: SelectionSchema.optional(),
    resources: ResourceTreeSchema.optional(),
    dag: DagControlsSchema.optional(),
    dataFlow: DataFlowSchema.optional(),
    operatorTable: OperatorTableSchema.optional(),
  })
  .strip();

export type ViewStateV2 = z.infer<typeof ViewStateV2Schema>;

export const ViewStateV3Schema = z
  .object({
    route: RouteV3Schema,
    timeline: TimelineSchema.optional(),
    selection: SelectionSchema.optional(),
    resources: ResourceTreeSchema.optional(),
    dag: DagControlsSchema.optional(),
    dataFlow: DataFlowSchema.optional(),
    operatorTable: OperatorTableSchema.optional(),
    entities: EntitiesSchema.optional(),
  })
  .strip()
  .superRefine((state, context) => {
    if (state.route.tab !== 'entities' && !state.timeline?.zoomRange) {
      context.addIssue({
        code: 'custom',
        path: ['timeline'],
        message: 'Timeline state is required for timeline and operator links',
      });
    }
    if (state.route.tab !== 'entities' && state.entities) {
      context.addIssue({
        code: 'custom',
        path: ['entities'],
        message: 'Entity state is only valid for entity links',
      });
    }
  });

export type ViewStateV3 = z.infer<typeof ViewStateV3Schema>;
export type ViewState = ViewStateV3;
export type ViewStateTab = ViewStateV3['route']['tab'];
export type ViewStateEntitiesState = NonNullable<ViewStateV3['entities']>;

export const ViewStateSearchSchema = z
  .object({
    s: z.string().optional(),
  })
  .strip();

export type ViewStateSearch = z.infer<typeof ViewStateSearchSchema>;

export function validateViewStateSearch(search: unknown): ViewStateSearch {
  const result = ViewStateSearchSchema.safeParse(search);
  return result.success ? result.data : {};
}
