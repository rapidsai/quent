// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useCallback, useMemo, useState } from 'react';
import { useAtom } from 'jotai';
import type { EntityRef, FiniteStateMachine, QueryBundle, ZoomRange } from '@quent/utils';
import { selectedTimelineEntityIdAtom } from '@/atoms/resourceTree';
import { EntityDetailDrawer } from '@/components/EntityDetailDrawer';
import { useNvtxTreeModel } from './NvtxTree';
import { createLongEntitiesTimelineSubRow, createOperatorGanttTimelineSubRow } from './sub-rows';
import {
  useResourceTimelinesTreeModel,
  type ResourceTimelineSubRow,
  type SiblingPinning,
} from './ResourceTimelinesTree';
import { TimelineTreeTable, useTimelineTreeSetup } from './TimelineTreeTable';
import { useFullDurationZeroUtilizationResourceIds } from './useFullDurationZeroUtilizationResourceIds';

export interface QueryResourceTreeProps {
  engineId: string;
  queryBundle: QueryBundle<EntityRef>;
  resourceSubRows?: readonly ResourceTimelineSubRow[];
  initialZoomRange?: ZoomRange;
  seedRootExpanded?: boolean;
}

export function QueryResourceTree({
  queryBundle,
  engineId,
  resourceSubRows,
  initialZoomRange,
  seedRootExpanded = true,
}: QueryResourceTreeProps) {
  const { durationSeconds, isDark } = useTimelineTreeSetup(queryBundle, initialZoomRange);
  const { entities } = queryBundle;

  const [drawerFsm, setDrawerFsm] = useState<FiniteStateMachine | null>(null);
  const [selectedEntityId, setSelectedEntityId] = useAtom(selectedTimelineEntityIdAtom);
  const toggleDrawerFsm = useCallback(
    (fsm: FiniteStateMachine) => {
      const next = selectedEntityId === fsm.id ? null : fsm;
      setDrawerFsm(next);
      setSelectedEntityId(next?.id ?? null);
    },
    [selectedEntityId, setSelectedEntityId]
  );
  const resolveDrawerFsm = useCallback(
    (fsm: FiniteStateMachine) => {
      if (fsm.id === selectedEntityId) {
        setDrawerFsm(fsm);
      }
    },
    [selectedEntityId]
  );
  const closeDrawer = useCallback(() => {
    setDrawerFsm(null);
    setSelectedEntityId(null);
  }, [setSelectedEntityId]);

  const resourceLabel = useCallback(
    (id: string) => {
      const resource = entities.resources[id];
      return resource ? `${resource.instance_name} (${resource.type_name})` : id;
    },
    [entities.resources]
  );
  const operatorLabel = useCallback(
    (id: string) => {
      const operator = entities.operators[id];
      return operator ? (operator.instance_name ?? operator.operator_type_name ?? id) : id;
    },
    [entities.operators]
  );

  const operatorGanttSubRow = useMemo(
    () => createOperatorGanttTimelineSubRow({ queryBundle, isDark }),
    [isDark, queryBundle]
  );
  const zeroUtilizationResourceIds = useFullDurationZeroUtilizationResourceIds(
    engineId,
    queryBundle.query_id,
    queryBundle.duration_s,
    entities,
    resourceSubRows === undefined
  );
  const longEntitiesSubRow = useMemo(
    () =>
      createLongEntitiesTimelineSubRow({
        engineId,
        queryBundle,
        isDark,
        onEntitySelect: toggleDrawerFsm,
        selectedEntityId: selectedEntityId ?? undefined,
        onSelectedEntityResolve: resolveDrawerFsm,
        onBackgroundClick: closeDrawer,
        zeroUtilizationResourceIds,
      }),
    [
      closeDrawer,
      engineId,
      isDark,
      queryBundle,
      resolveDrawerFsm,
      selectedEntityId,
      toggleDrawerFsm,
      zeroUtilizationResourceIds,
    ]
  );
  const defaultResourceSubRows = useMemo(
    () => [operatorGanttSubRow, longEntitiesSubRow],
    [longEntitiesSubRow, operatorGanttSubRow]
  );
  const nvtxTree = useNvtxTreeModel({ engineId, queryBundle, isDark });
  // NVTX rows share the resource tree's pinned section and "pin all" button.
  const nvtxPinning = useMemo<SiblingPinning>(
    () => ({
      fullRoots: nvtxTree.fullTree ? [nvtxTree.fullTree] : [],
      displayedRoots: nvtxTree.trees,
      matchIds: nvtxTree.pinnableMatchIds,
    }),
    [nvtxTree.fullTree, nvtxTree.pinnableMatchIds, nvtxTree.trees]
  );
  const resourceTree = useResourceTimelinesTreeModel({
    engineId,
    queryBundle,
    isDark,
    subRows: resourceSubRows ?? defaultResourceSubRows,
    seedRootExpanded,
    siblingPinning: nvtxPinning,
  });
  const highlightedItemIds = new Set([
    ...(resourceTree.highlightedItemIds ?? []),
    ...(nvtxTree.highlightedItemIds ?? []),
  ]);
  const indicatorItemIds = new Set([
    ...(resourceTree.indicatorItemIds ?? []),
    ...(nvtxTree.indicatorItemIds ?? []),
  ]);
  const hasFilterMatches = resourceTree.filterMatchCount + nvtxTree.filterMatchCount > 0;
  const trees =
    resourceTree.isFilterActive && resourceTree.showOthers && !hasFilterMatches
      ? []
      : [resourceTree, nvtxTree];

  return (
    <TimelineTreeTable
      durationSeconds={durationSeconds}
      isDark={isDark}
      trees={trees}
      controls={{ ...resourceTree, highlightedItemIds, indicatorItemIds }}
    >
      <EntityDetailDrawer
        fsm={drawerFsm}
        resourceLabel={resourceLabel}
        operatorLabel={operatorLabel}
        onClose={closeDrawer}
        queryBundle={queryBundle}
      />
    </TimelineTreeTable>
  );
}
