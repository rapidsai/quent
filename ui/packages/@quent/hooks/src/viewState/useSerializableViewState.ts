// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useCallback } from 'react';
import { useStore } from 'jotai';
import type { SortingState } from '@tanstack/react-table';
import {
  resolveSelectedOperatorSelections,
  type ContinuousPaletteName,
  type DagLayoutDirection,
  type ScaleType,
  type NodeLabelField,
  type Operator,
  type PipeRef,
} from '@quent/utils';
import {
  operatorSelectionActionAtom,
  operatorSelectionAtom,
  selectedOperatorIdsAtom,
  selectedPlanIdAtom,
} from '../atoms/dag';
import { operatorRuleAtom, ruleSelectedNodeIdsAtom } from '../atoms/operatorRule';
import { EMPTY_OPERATOR_RULE, isOperatorRuleEmpty, type OperatorRule } from '../dag/operatorRule';
import {
  dataFlowEnabledAtom,
  dataFlowIsPlayingAtom,
  dataFlowLabelMeasureAtom,
  dataFlowSelectedDimensionsAtom,
  playheadLineTimeMsAtom,
  playheadTimeSAtom,
  selectedDataFlowMeasureAtom,
} from '../atoms/dataFlow';
import {
  edgeColorPaletteAtom,
  nodeColorPaletteAtom,
  selectedColorField,
  selectedDagLayoutDirectionAtom,
  selectedEdgeColorFieldAtom,
  selectedScaleTypeAtom,
  selectedEdgeWidthFieldAtom,
  selectedNodeLabelFieldAtom,
} from '../atoms/dagControls';
import {
  aggModeAtomFamily,
  enabledIndicesAtomFamily,
  indexOrderAtomFamily,
  selectedStatsAtomFamily,
  sortingAtomFamily,
  statOrderAtomFamily,
  type AggMode,
} from '../atoms/pivotTable';
import { inspectedPipeRefsAtom } from '../atoms/pipeInspection';
import { longEntityDensityAtom, type LongEntityDensity } from '../atoms/timeline';

export interface SerializableDagControls {
  nodeColorField: string | null;
  nodeColorPalette: ContinuousPaletteName;
  edgeWidthField: string | null;
  edgeColorField: string | null;
  edgeColorPalette: ContinuousPaletteName;
  nodeLabelField: NodeLabelField;
  layoutDirection: DagLayoutDirection;
  scaleType: ScaleType;
}

export interface SerializableDataFlowState {
  enabled: boolean;
  measure: string | null;
  labelMeasure: string | null;
  dimensions: string[] | null;
  playheadS: number | null;
}

export interface SerializableOperatorTableState {
  groupingOrder?: string[];
  enabledGroups?: string[];
  visibleStats?: string[];
  aggregation?: AggMode;
  sort?: SortingState;
}

export interface SerializableTimelineState {
  longEntityDensity: LongEntityDensity;
}

export interface SerializableViewState {
  selection: {
    planId: string;
    operatorNodeIds: string[];
    /** The active Selection rule, when one is set. */
    rule?: OperatorRule;
    /** The selected nodes the rule added, as opposed to ones the user picked by hand. */
    ruleNodeIds?: string[];
    pipes?: readonly PipeRef[];
  };
  dag: SerializableDagControls;
  dataFlow: SerializableDataFlowState;
  operatorTable: SerializableOperatorTableState;
  timeline: SerializableTimelineState;
}

export interface HydratableViewState {
  selection?: {
    planId?: string;
    operatorNodeIds?: readonly string[];
    rule?: OperatorRule;
    ruleNodeIds?: readonly string[];
    pipes?: readonly PipeRef[];
  };
  dag?: Partial<SerializableDagControls>;
  dataFlow?: Partial<SerializableDataFlowState>;
  operatorTable?: SerializableOperatorTableState;
  timeline?: Partial<SerializableTimelineState>;
}

interface SerializableViewStateOptions {
  operatorTablePersistKey: string;
  operatorTableGroupKeys: readonly string[];
  operators: readonly Operator[];
}

export function useSerializableViewState({
  operatorTablePersistKey,
  operatorTableGroupKeys,
  operators,
}: SerializableViewStateOptions) {
  const store = useStore();

  const read = useCallback((): SerializableViewState => {
    const selectedStats = store.get(selectedStatsAtomFamily(operatorTablePersistKey));
    const statOrder = store.get(statOrderAtomFamily(operatorTablePersistKey));
    const orderedStats = statOrder ?? (selectedStats ? [...selectedStats] : null);
    const enabledIndices = store.get(enabledIndicesAtomFamily(operatorTablePersistKey));
    const rule = store.get(operatorRuleAtom);
    const ruleNodeIds = [...store.get(ruleSelectedNodeIdsAtom)].sort();

    return {
      selection: {
        planId: store.get(selectedPlanIdAtom),
        operatorNodeIds: [...store.get(selectedOperatorIdsAtom)].sort(),
        ...(isOperatorRuleEmpty(rule) ? {} : { rule }),
        ...(ruleNodeIds.length > 0 ? { ruleNodeIds } : {}),
        ...(store.get(inspectedPipeRefsAtom).length > 0
          ? { pipes: store.get(inspectedPipeRefsAtom) }
          : {}),
      },
      dag: {
        nodeColorField: store.get(selectedColorField),
        nodeColorPalette: store.get(nodeColorPaletteAtom),
        edgeWidthField: store.get(selectedEdgeWidthFieldAtom),
        edgeColorField: store.get(selectedEdgeColorFieldAtom),
        edgeColorPalette: store.get(edgeColorPaletteAtom),
        nodeLabelField: store.get(selectedNodeLabelFieldAtom),
        layoutDirection: store.get(selectedDagLayoutDirectionAtom),
        scaleType: store.get(selectedScaleTypeAtom),
      },
      dataFlow: {
        enabled: store.get(dataFlowEnabledAtom),
        measure: store.get(selectedDataFlowMeasureAtom),
        labelMeasure: store.get(dataFlowLabelMeasureAtom),
        dimensions: store.get(dataFlowSelectedDimensionsAtom)
          ? [...store.get(dataFlowSelectedDimensionsAtom)!].sort()
          : null,
        playheadS: store.get(playheadTimeSAtom),
      },
      operatorTable: {
        ...(store.get(indexOrderAtomFamily(operatorTablePersistKey)) && {
          groupingOrder: store.get(indexOrderAtomFamily(operatorTablePersistKey))!,
        }),
        ...(enabledIndices && {
          enabledGroups: operatorTableGroupKeys.filter(key => enabledIndices[key]),
        }),
        ...(selectedStats &&
          orderedStats && {
            visibleStats: orderedStats.filter(stat => selectedStats.has(stat)),
          }),
        ...(store.get(aggModeAtomFamily(operatorTablePersistKey)) && {
          aggregation: store.get(aggModeAtomFamily(operatorTablePersistKey))!,
        }),
        ...(store.get(sortingAtomFamily(operatorTablePersistKey)) && {
          sort: store.get(sortingAtomFamily(operatorTablePersistKey))!,
        }),
      },
      timeline: {
        longEntityDensity: store.get(longEntityDensityAtom),
      },
    };
  }, [operatorTableGroupKeys, operatorTablePersistKey, store]);

  const hydrate = useCallback(
    (state: HydratableViewState) => {
      if (state.selection?.planId !== undefined) {
        store.set(selectedPlanIdAtom, state.selection.planId);
      }
      const { operatorNodeIds, rule, ruleNodeIds } = state.selection ?? {};
      // A link with a selection section is a full restore, and capture leaves out an empty
      // selection and rule, so anything it omits must be cleared. Callers with no selection
      // section are partial updates and leave the current selection alone.
      if (state.selection !== undefined) {
        store.set(operatorSelectionActionAtom, {
          type: 'replace',
          selections: resolveSelectedOperatorSelections(operators, operatorNodeIds ?? []),
          detailAttention: 'none',
        });
        // The restored selection replaces the old one, so a rule the link omits must not linger.
        store.set(operatorRuleAtom, rule ?? EMPTY_OPERATOR_RULE);
        // Keep every owned node that still exists, selected or not: an unselected one is a node
        // the user turned off, and dropping it would let the rule select it again.
        const restored = store.get(operatorSelectionAtom).selections;
        const knownIds = new Set(operators.map(operator => operator.id));
        store.set(
          ruleSelectedNodeIdsAtom,
          new Set(
            (ruleNodeIds ?? []).filter(nodeId => restored.has(nodeId) || knownIds.has(nodeId))
          )
        );
      }

      if (state.selection?.pipes) {
        store.set(inspectedPipeRefsAtom, state.selection.pipes);
      }
      const dag = state.dag;
      if (dag?.nodeColorField !== undefined) {
        store.set(selectedColorField, dag.nodeColorField);
      }
      if (dag?.nodeColorPalette !== undefined) {
        store.set(nodeColorPaletteAtom, dag.nodeColorPalette);
      }
      if (dag?.edgeWidthField !== undefined) {
        store.set(selectedEdgeWidthFieldAtom, dag.edgeWidthField);
      }
      if (dag?.edgeColorField !== undefined) {
        store.set(selectedEdgeColorFieldAtom, dag.edgeColorField);
      }
      if (dag?.edgeColorPalette !== undefined) {
        store.set(edgeColorPaletteAtom, dag.edgeColorPalette);
      }
      if (dag?.nodeLabelField !== undefined) {
        store.set(selectedNodeLabelFieldAtom, dag.nodeLabelField);
      }
      if (dag?.layoutDirection !== undefined) {
        store.set(selectedDagLayoutDirectionAtom, dag.layoutDirection);
      }
      if (dag?.scaleType !== undefined) {
        store.set(selectedScaleTypeAtom, dag.scaleType);
      }

      const dataFlow = state.dataFlow;
      if (dataFlow?.enabled !== undefined) {
        store.set(dataFlowEnabledAtom, dataFlow.enabled);
      }
      if (dataFlow?.measure !== undefined) {
        store.set(selectedDataFlowMeasureAtom, dataFlow.measure);
      }
      if (dataFlow?.labelMeasure !== undefined) {
        store.set(dataFlowLabelMeasureAtom, dataFlow.labelMeasure);
      }
      if (dataFlow?.dimensions !== undefined) {
        store.set(
          dataFlowSelectedDimensionsAtom,
          dataFlow.dimensions === null ? null : new Set(dataFlow.dimensions)
        );
      }
      if (dataFlow?.playheadS !== undefined) {
        store.set(playheadTimeSAtom, dataFlow.playheadS);
      }
      store.set(dataFlowIsPlayingAtom, false);
      store.set(playheadLineTimeMsAtom, null);

      const table = state.operatorTable;
      if (table?.groupingOrder !== undefined) {
        store.set(indexOrderAtomFamily(operatorTablePersistKey), table.groupingOrder);
      }
      if (table?.enabledGroups !== undefined) {
        const enabled = new Set(table.enabledGroups);
        store.set(
          enabledIndicesAtomFamily(operatorTablePersistKey),
          Object.fromEntries(operatorTableGroupKeys.map(key => [key, enabled.has(key)]))
        );
      }
      if (table?.visibleStats !== undefined) {
        store.set(selectedStatsAtomFamily(operatorTablePersistKey), new Set(table.visibleStats));
        store.set(statOrderAtomFamily(operatorTablePersistKey), table.visibleStats);
      }
      if (table?.aggregation !== undefined) {
        store.set(aggModeAtomFamily(operatorTablePersistKey), table.aggregation);
      }
      if (table?.sort !== undefined) {
        store.set(sortingAtomFamily(operatorTablePersistKey), table.sort);
      }

      if (state.timeline?.longEntityDensity !== undefined) {
        store.set(longEntityDensityAtom, state.timeline.longEntityDensity);
      }
    },
    [operatorTableGroupKeys, operatorTablePersistKey, operators, store]
  );

  return { read, hydrate } as const;
}
