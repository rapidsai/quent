// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { ReactNode } from 'react';
import type { TreeTableItem } from '@quent/components';
import type { TimelineTreeItem } from '../TimelineTreeTable';

export interface ResourceTimelineSubRow {
  id: string;
  /** Short name of the row, as plain text. */
  label: string;
  /** Type of the synthetic row that owns and renders the attached chart. */
  rowType: string;
  /** Whether adding this chart turns a former leaf into an initially expanded owner. */
  expandOwnerByDefault: boolean;
  /**
   * Whether the chart row is pinned together with its owner instead of on its own. The owner's
   * pinned copy shows the chart row beneath it, and the chart row has no pin button.
   */
  pinsWithOwner: boolean;
  injectRows: (rootItem: TreeTableItem) => TreeTableItem;
  matches: (item: TimelineTreeItem) => boolean;
  renderLabel: (item: TimelineTreeItem, description?: ReactNode) => ReactNode;
  renderTimeline: (item: TimelineTreeItem) => ReactNode;
}

export function TimelineSubRowLabel({
  children,
  description,
}: {
  children: string;
  description?: ReactNode;
}) {
  return (
    <span className="flex min-w-0 items-center">
      <span aria-hidden className="mr-4 h-4 w-4 shrink-0" />
      <span className="flex min-w-0 flex-1 flex-col gap-1">
        <span className="truncate text-xs leading-none text-muted-foreground">{children}</span>
        {description != null && (
          <span className="truncate text-[11px] font-normal leading-none text-muted-foreground">
            {description}
          </span>
        )}
      </span>
    </span>
  );
}

export function createSyntheticSubRow(id: string, type: string): TreeTableItem {
  return { id, type, entity: {} as TreeTableItem['entity'] };
}

/** Recursively rewrite each node's children; used to splice synthetic subrows into the tree. */
export function mapTreeItems(
  item: TreeTableItem,
  mapChildren: (item: TreeTableItem, children: TreeTableItem[]) => TreeTableItem[]
): TreeTableItem {
  const transformed = item.children?.map(child => mapTreeItems(child, mapChildren)) ?? [];
  const children = mapChildren(item, transformed);
  return children.length ? { ...item, children } : { ...item };
}

export function createTimelineSubRow({
  id,
  rowType,
  injectRows,
  label,
  renderTimeline,
  expandOwnerByDefault = false,
  pinsWithOwner = false,
}: {
  id: string;
  rowType: string;
  injectRows: ResourceTimelineSubRow['injectRows'];
  label: string;
  renderTimeline: ResourceTimelineSubRow['renderTimeline'];
  expandOwnerByDefault?: boolean;
  pinsWithOwner?: boolean;
}): ResourceTimelineSubRow {
  return {
    id,
    label,
    rowType,
    expandOwnerByDefault,
    pinsWithOwner,
    injectRows,
    matches: item => item.type === rowType,
    renderLabel: (_item, description) => (
      <TimelineSubRowLabel description={description}>{label}</TimelineSubRowLabel>
    ),
    renderTimeline: item => {
      // Chart interactions must not select the attached row.
      return (
        <div className="h-full cursor-default" onClick={event => event.stopPropagation()}>
          {renderTimeline(item)}
        </div>
      );
    },
  };
}
