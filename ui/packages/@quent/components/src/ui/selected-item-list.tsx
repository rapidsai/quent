// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useCallback, type ReactNode } from 'react';
import { GripVertical, X } from 'lucide-react';
import { cn } from '@quent/utils';
import { useDragReorder, type DragReorderPosition } from './use-drag-reorder';

export interface SelectedItemListProps<T> {
  items: readonly T[];
  getItemId: (item: T) => string;
  getItemLabel: (item: T) => string;
  getItemTitle?: (item: T) => string;
  onRemoveItem: (itemId: string) => void;
  onReorderItems?: (orderedItemIds: string[]) => void;
  emptyState?: ReactNode;
  className?: string;
  itemClassName?: string;
}

/** Non-truncating, vertically ordered selection rows with remove and reorder controls. */
export function SelectedItemList<T>({
  items,
  getItemId,
  getItemLabel,
  getItemTitle = getItemLabel,
  onRemoveItem,
  onReorderItems,
  emptyState,
  className,
  itemClassName,
}: SelectedItemListProps<T>) {
  const commitDrop = useCallback(
    (draggedId: string, targetId: string, position: DragReorderPosition) => {
      if (!onReorderItems || draggedId === targetId) {
        return;
      }
      const ordered = items.map(getItemId);
      const withoutDragged = ordered.filter(itemId => itemId !== draggedId);
      const targetIndex = withoutDragged.indexOf(targetId);
      if (targetIndex < 0) {
        return;
      }
      withoutDragged.splice(targetIndex + (position === 'after' ? 1 : 0), 0, draggedId);
      onReorderItems(withoutDragged);
    },
    [getItemId, items, onReorderItems]
  );
  const dragDrop = useDragReorder(commitDrop, 'vertical');

  if (items.length === 0) {
    return emptyState;
  }

  return (
    <div
      role="list"
      className={cn(
        'w-full overflow-hidden rounded-md border border-border/70 bg-background',
        className
      )}
    >
      {items.map(item => {
        const id = getItemId(item);
        const dropPosition = dragDrop.getDropTargetPosition(id);
        return (
          <div
            key={id}
            role="listitem"
            draggable={onReorderItems !== undefined}
            onDragStart={event => dragDrop.handleDragStart(event, id)}
            onDragOver={event => dragDrop.handleDragOver(event, id)}
            onDragLeave={event => dragDrop.handleDragLeave(event, id)}
            onDrop={event => dragDrop.handleDrop(event, id)}
            onDragEnd={dragDrop.handleDragEnd}
            className={cn(
              'flex min-h-8 w-full items-center gap-2 border-b border-border/60 px-2 py-1.5 text-xs last:border-b-0',
              onReorderItems && 'cursor-grab select-none active:cursor-grabbing',
              dragDrop.draggedId === id && 'opacity-45',
              itemClassName
            )}
            style={
              dropPosition
                ? {
                    boxShadow:
                      dropPosition === 'before'
                        ? 'inset 0 3px 0 hsl(var(--primary))'
                        : 'inset 0 -3px 0 hsl(var(--primary))',
                  }
                : undefined
            }
          >
            {onReorderItems && (
              <GripVertical aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
            )}
            <span
              className="min-w-0 flex-1 whitespace-normal break-words"
              title={getItemTitle(item)}
            >
              {getItemLabel(item)}
            </span>
            <button
              type="button"
              draggable={false}
              aria-label={`Remove ${getItemLabel(item)}`}
              onPointerDown={event => event.stopPropagation()}
              onClick={event => {
                event.stopPropagation();
                onRemoveItem(id);
              }}
              className="shrink-0 cursor-pointer rounded-sm p-0.5 text-muted-foreground transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
            >
              <X className="size-3" />
            </button>
          </div>
        );
      })}
    </div>
  );
}
