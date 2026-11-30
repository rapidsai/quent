// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

export type DragReorderPosition = 'before' | 'after';

interface DropIndicator {
  id: string;
  position: DragReorderPosition;
}

export function useDragReorder(
  onDropCommit: (draggedId: string, targetId: string, position: DragReorderPosition) => void
) {
  const [draggedId, setDraggedId] = useState<string | null>(null);
  const [dropIndicator, setDropIndicator] = useState<DropIndicator | null>(null);
  const draggedIdRef = useRef<string | null>(null);

  const reset = useCallback(() => {
    draggedIdRef.current = null;
    setDraggedId(null);
    setDropIndicator(null);
  }, []);

  const getDropPosition = useCallback(
    (event: React.DragEvent<HTMLElement>): DragReorderPosition => {
      const rect = event.currentTarget.getBoundingClientRect();
      return event.clientX - rect.left < rect.width / 2 ? 'before' : 'after';
    },
    []
  );

  const handleDragStart = useCallback((event: React.DragEvent<HTMLElement>, itemId: string) => {
    draggedIdRef.current = itemId;
    setDropIndicator(null);
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('text/plain', itemId);
  }, []);

  const handleDragOver = useCallback(
    (event: React.DragEvent<HTMLElement>, targetId: string) => {
      event.preventDefault();
      const activeDraggedId = draggedIdRef.current;
      if (activeDraggedId == null || activeDraggedId === targetId) {
        return;
      }
      setDraggedId(current => (current === activeDraggedId ? current : activeDraggedId));
      const position = getDropPosition(event);
      setDropIndicator(current =>
        current?.id === targetId && current.position === position
          ? current
          : { id: targetId, position }
      );
      event.dataTransfer.dropEffect = 'move';
    },
    [getDropPosition]
  );

  const handleDragLeave = useCallback((event: React.DragEvent<HTMLElement>, targetId: string) => {
    const related = event.relatedTarget as Node | null;
    if (!related || !event.currentTarget.contains(related)) {
      setDropIndicator(current => (current?.id === targetId ? null : current));
    }
  }, []);

  const handleDrop = useCallback(
    (event: React.DragEvent<HTMLElement>, targetId: string) => {
      event.preventDefault();
      const activeDraggedId = draggedIdRef.current;
      if (activeDraggedId && activeDraggedId !== targetId) {
        const position =
          dropIndicator?.id === targetId ? dropIndicator.position : getDropPosition(event);
        onDropCommit(activeDraggedId, targetId, position);
      }
      reset();
    },
    [dropIndicator, getDropPosition, onDropCommit, reset]
  );

  useEffect(() => {
    if (!draggedId) {
      return;
    }
    const cancel = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        reset();
      }
    };
    window.addEventListener('keydown', cancel);
    return () => window.removeEventListener('keydown', cancel);
  }, [draggedId, reset]);

  const getDropTargetPosition = useCallback(
    (itemId: string) => (dropIndicator?.id === itemId ? dropIndicator.position : undefined),
    [dropIndicator]
  );

  return useMemo(
    () => ({
      draggedId,
      getDropTargetPosition,
      handleDragStart,
      handleDragOver,
      handleDragLeave,
      handleDrop,
      handleDragEnd: reset,
    }),
    [
      draggedId,
      getDropTargetPosition,
      handleDragStart,
      handleDragOver,
      handleDragLeave,
      handleDrop,
      reset,
    ]
  );
}
