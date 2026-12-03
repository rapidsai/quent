// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useCallback, useEffect, useMemo, useRef } from 'react';
import { useAtomValueRawSync, useSetAtom, useStore } from 'jotai';
import {
  defaultExpandedIdsAtom,
  expandedIdsAtom,
  initializedAttachedRowIdsAtom,
  sharedCollapsedIdsAtom,
} from '@/atoms/resourceTree';

interface ExpandableTreeItem {
  id: string;
  children?: readonly ExpandableTreeItem[];
}

// Seed matching paths into user-controlled state so found rows appear without staying forced open.
export function useAutoExpandMatchingAncestors(
  root: ExpandableTreeItem | null,
  matchingIds: ReadonlySet<string>,
  enabled: boolean
) {
  const setExpandedIds = useSetAtom(expandedIdsAtom);
  const ancestorIds = useMemo(() => {
    const result = new Set<string>();
    if (!enabled || !root) {
      return result;
    }

    const visit = (item: ExpandableTreeItem): boolean => {
      const hasMatchingDescendant = item.children?.some(visit) ?? false;
      if (hasMatchingDescendant) {
        result.add(item.id);
      }
      return matchingIds.has(item.id) || hasMatchingDescendant;
    };
    visit(root);
    return result;
  }, [enabled, matchingIds, root]);

  useEffect(() => {
    if (ancestorIds.size === 0) {
      return;
    }
    setExpandedIds(previous => {
      const missingIds = [...ancestorIds].filter(id => !previous.has(id));
      return missingIds.length > 0 ? new Set([...previous, ...missingIds]) : previous;
    });
  }, [ancestorIds, setExpandedIds]);
}

/* getter/setter for tracking expanded IDs in the resource tree */
export function useExpandedIds(initialId?: string) {
  const expandedIds = useAtomValueRawSync(expandedIdsAtom);
  const setExpandedIds = useSetAtom(expandedIdsAtom);

  // Seed the initial id once without discarding expansion restored by other tree features.
  useEffect(() => {
    if (!initialId) {
      return;
    }
    setExpandedIds(prev => (prev.has(initialId) ? prev : new Set([...prev, initialId])));
  }, [initialId, setExpandedIds]);

  const handleExpandChange = useCallback(
    (itemId: string, isExpanded: boolean) => {
      setExpandedIds(prev => {
        const next = new Set(prev);
        if (isExpanded) {
          next.add(itemId);
        } else {
          next.delete(itemId);
        }
        return next;
      });
    },
    [setExpandedIds]
  );

  return { expandedIds, handleExpandChange } as const;
}

interface AttachedRow {
  id: string;
  ownerId?: string;
}

function withOwnersExpanded(expandedIds: ReadonlySet<string>, rows: readonly AttachedRow[]) {
  const next = new Set(expandedIds);
  for (const { ownerId } of rows) {
    if (ownerId) {
      next.add(ownerId);
    }
  }
  return next;
}

function withAttachedRowsShown(expandedIds: ReadonlySet<string>, rows: readonly AttachedRow[]) {
  const next = new Set(withOwnersExpanded(expandedIds, rows));
  for (const { id } of rows) {
    next.add(id);
  }
  return next;
}

function withAttachedRowsHidden(expandedIds: ReadonlySet<string>, rows: readonly AttachedRow[]) {
  const next = new Set(expandedIds);
  for (const { id } of rows) {
    next.delete(id);
  }
  return next;
}

/** Initializes attached rows from defaults while preserving user and shared-link choices. */
export function useInitializeAttachedRows(rows: readonly AttachedRow[], showRows: boolean) {
  const initializedIds = useAtomValueRawSync(initializedAttachedRowIdsAtom);
  const setInitializedIds = useSetAtom(initializedAttachedRowIdsAtom);
  const setExpandedIds = useSetAtom(expandedIdsAtom);
  const setDefaultExpandedIds = useSetAtom(defaultExpandedIdsAtom);
  const store = useStore();
  const previousShowRef = useRef(showRows);

  // Remember which ids are open only because of the defaults, so shared links can leave them out.
  useEffect(() => {
    const defaults = new Set<string>();
    for (const { id, ownerId } of rows) {
      if (ownerId) {
        defaults.add(ownerId);
      }
      if (showRows) {
        defaults.add(id);
      }
    }
    setDefaultExpandedIds(defaults);
  }, [rows, setDefaultExpandedIds, showRows]);

  useEffect(() => {
    const allNew = rows.filter(row => !initializedIds.has(row.id));
    if (allNew.length === 0) {
      return;
    }
    // Rows a shared link closed stay closed.
    const sharedCollapsed = store.get(sharedCollapsedIdsAtom);
    const owners = allNew.filter(({ ownerId }) => ownerId && !sharedCollapsed.has(ownerId));
    const shown = allNew.filter(({ id }) => !sharedCollapsed.has(id));
    // Owners open independently; `showRows` controls whether their attached charts are visible.
    setExpandedIds(previous => {
      const withOwners = withOwnersExpanded(previous, owners);
      return showRows
        ? withAttachedRowsShown(
            withOwners,
            shown.map(({ id }) => ({ id }))
          )
        : withOwners;
    });
    setInitializedIds(previous => new Set([...previous, ...allNew.map(({ id }) => id)]));
  }, [initializedIds, rows, setExpandedIds, setInitializedIds, showRows, store]);

  useEffect(() => {
    if (previousShowRef.current === showRows) {
      return;
    }
    previousShowRef.current = showRows;
    setExpandedIds(previous =>
      showRows ? withAttachedRowsShown(previous, rows) : withAttachedRowsHidden(previous, rows)
    );
  }, [rows, setExpandedIds, showRows]);
}
