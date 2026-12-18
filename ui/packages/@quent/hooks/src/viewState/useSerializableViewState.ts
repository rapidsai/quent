// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useCallback, useMemo } from 'react';
import { useStore, type WritableAtom } from 'jotai';
import {
  DAG_LAYOUT_DIRECTION,
  NODE_LABEL_FIELD,
  SCALE_TYPE,
  resolveSelectedOperatorSelections,
  type Operator,
  type ZoomRange,
} from '@quent/utils';
import {
  operatorSelectionActionAtom,
  selectedOperatorIdsAtom,
  selectedPlanIdAtom,
} from '../atoms/dag';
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
} from '../atoms/pivotTable';
import { inspectedPipeRefsAtom } from '../atoms/pipeInspection';
import { LONG_ENTITY_DENSITY_DEFAULT, longEntityDensityAtom } from '../atoms/timeline';
import { defineFieldBindings } from './viewStateBindings';

interface SerializableViewStateOptions<Group extends string> {
  operatorTablePersistKey: string;
  operatorTableGroupKeys: readonly Group[];
  operatorTableDefaultGroups: Readonly<Record<Group, boolean>>;
  operators: readonly Operator[];
}

interface BindingContext {
  store: ReturnType<typeof useStore>;
  operators: readonly Operator[];
  zoomRange: ZoomRange | null;
}

const defineBindings = defineFieldBindings<BindingContext>();

function atomField<Value, Encoded extends Value>(
  atom: WritableAtom<Value, [NoInfer<Value>], unknown>,
  encode: (value: Value, context: BindingContext) => Encoded | undefined,
  resetOnMissing?: Value
) {
  return {
    capture: (context: BindingContext) => encode(context.store.get(atom), context),
    restore: ({ store }: BindingContext, value: Encoded | undefined) => {
      if (value !== undefined) {
        store.set(atom, value);
      } else if (resetOnMissing !== undefined) {
        store.set(atom, resetOnMissing);
      }
    },
  };
}

function defaultedAtomField<Value>(
  atom: WritableAtom<Value, [NoInfer<Value>], unknown>,
  defaultValue: NoInfer<Value>,
  resetOnMissing = false
) {
  return atomField(
    atom,
    value => (value === defaultValue ? undefined : value),
    resetOnMissing ? defaultValue : undefined
  );
}

const nonBlank = (value: string | null) => value || undefined;
const nonNull = <Value>(value: Value | null) => value ?? undefined;

function createBindings<Group extends string>(
  persistKey: string,
  groupKeys: readonly Group[],
  defaultGroups: Readonly<Record<Group, boolean>>
) {
  const validGroups: ReadonlySet<string> = new Set(groupKeys);
  const isGroup = (key: string): key is Group => validGroups.has(key);
  const enabledIndicesAtom = enabledIndicesAtomFamily(persistKey);
  const selectedStatsAtom = selectedStatsAtomFamily(persistKey);
  const statOrderAtom = statOrderAtomFamily(persistKey);

  const dataFlow = defineBindings({
    enabled: defaultedAtomField(dataFlowEnabledAtom, true),
    measure: atomField(selectedDataFlowMeasureAtom, nonBlank),
    labelMeasure: atomField(dataFlowLabelMeasureAtom, nonBlank),
    dimensions: {
      capture: ({ store }) => {
        const dimensions = store.get(dataFlowSelectedDimensionsAtom);
        return dimensions?.size ? [...dimensions].sort() : undefined;
      },
      restore: ({ store }, dimensions: string[] | undefined) => {
        if (dimensions !== undefined) {
          store.set(dataFlowSelectedDimensionsAtom, new Set(dimensions));
        }
      },
    },
    playheadS: atomField(playheadTimeSAtom, (value, { zoomRange }) =>
      value !== null && (!zoomRange || Math.abs(value - zoomRange.start) > Number.EPSILON)
        ? value
        : undefined
    ),
  });

  // Each field opts in here and in the app's versioned wire schema.
  return defineBindings({
    selection: defineBindings({
      planId: atomField(selectedPlanIdAtom, nonBlank),
      operatorNodeIds: {
        capture: ({ store }) => {
          const ids = store.get(selectedOperatorIdsAtom);
          return ids.size ? [...ids].sort() : undefined;
        },
        restore: ({ store, operators }, ids: string[] | undefined) => {
          if (ids !== undefined) {
            store.set(operatorSelectionActionAtom, {
              type: 'replace',
              selections: resolveSelectedOperatorSelections(operators, ids),
              detailAttention: 'none',
            });
          }
        },
      },
      pipes: atomField(inspectedPipeRefsAtom, pipes => (pipes.length ? [...pipes] : undefined)),
    }),
    dag: defineBindings({
      nodeColorField: atomField(selectedColorField, nonBlank),
      nodeColorPalette: defaultedAtomField(nodeColorPaletteAtom, 'blue'),
      edgeWidthField: atomField(selectedEdgeWidthFieldAtom, nonBlank),
      edgeColorField: atomField(selectedEdgeColorFieldAtom, nonBlank),
      edgeColorPalette: defaultedAtomField(edgeColorPaletteAtom, 'teal'),
      nodeLabelField: defaultedAtomField(selectedNodeLabelFieldAtom, NODE_LABEL_FIELD.NAME),
      layoutDirection: defaultedAtomField(
        selectedDagLayoutDirectionAtom,
        DAG_LAYOUT_DIRECTION.BOTTOM_TO_TOP
      ),
      scaleType: defaultedAtomField(selectedScaleTypeAtom, SCALE_TYPE.LOG),
    }),
    dataFlow: {
      capture: dataFlow.capture,
      restore: (context, state: Parameters<typeof dataFlow.restore>[1]) => {
        dataFlow.restore(context, state);
        context.store.set(dataFlowIsPlayingAtom, false);
        context.store.set(playheadLineTimeMsAtom, null);
      },
    },
    operatorTable: defineBindings({
      groupingOrder: atomField(indexOrderAtomFamily(persistKey), order => order?.filter(isGroup)),
      enabledGroups: {
        capture: ({ store }) => {
          const enabled = store.get(enabledIndicesAtom);
          return enabled && groupKeys.some(key => !!enabled[key] !== defaultGroups[key])
            ? groupKeys.filter(key => enabled[key])
            : undefined;
        },
        restore: ({ store }, groups: Group[] | undefined) => {
          if (groups !== undefined) {
            const enabled = new Set(groups);
            store.set(
              enabledIndicesAtom,
              Object.fromEntries(groupKeys.map(key => [key, enabled.has(key)]))
            );
          }
        },
      },
      visibleStats: {
        capture: ({ store }) => {
          const selected = store.get(selectedStatsAtom);
          return selected
            ? (store.get(statOrderAtom) ?? [...selected]).filter(stat => selected.has(stat))
            : undefined;
        },
        restore: ({ store }, stats: string[] | undefined) => {
          if (stats !== undefined) {
            store.set(selectedStatsAtom, new Set(stats));
            store.set(statOrderAtom, stats);
          }
        },
      },
      aggregation: atomField(aggModeAtomFamily(persistKey), nonNull),
      sort: atomField(sortingAtomFamily(persistKey), nonNull),
    }),
    timeline: defineBindings({
      longEntityDensity: defaultedAtomField(
        longEntityDensityAtom,
        LONG_ENTITY_DENSITY_DEFAULT,
        true
      ),
    }),
  });
}

export function useSerializableViewState<Group extends string>({
  operatorTablePersistKey,
  operatorTableGroupKeys,
  operatorTableDefaultGroups,
  operators,
}: SerializableViewStateOptions<Group>) {
  const store = useStore();
  const bindings = useMemo(
    () =>
      createBindings(operatorTablePersistKey, operatorTableGroupKeys, operatorTableDefaultGroups),
    [operatorTableDefaultGroups, operatorTableGroupKeys, operatorTablePersistKey]
  );
  const read = useCallback(
    (zoomRange: ZoomRange | null) => bindings.capture({ store, operators, zoomRange }) ?? {},
    [bindings, operators, store]
  );
  const hydrate = useCallback(
    (state: Parameters<typeof bindings.restore>[1]) =>
      bindings.restore({ store, operators, zoomRange: null }, state),
    [bindings, operators, store]
  );

  return { read, hydrate } as const;
}
