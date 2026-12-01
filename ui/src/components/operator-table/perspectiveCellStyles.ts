// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { HTMLPerspectiveViewerElement } from '@perspective-dev/viewer';
import type { HTMLPerspectiveViewerDatagridPluginElement } from '@perspective-dev/viewer-datagrid';
import { gradientBg } from '@quent/components';
import {
  computeScaleRange,
  continuousColor,
  type ContinuousPaletteName,
  type ScaleRange,
  type ScaleType,
} from '@quent/utils';
import { displayPerspectiveColumnName, type PerspectiveDropPosition } from './perspectiveControls';

const OPERATOR_TYPE_COLUMNS = new Set(['Logical Operator Type', 'Physical Operator Type']);
const OPERATOR_TYPE_COLOR_MARKER = 'quentOperatorTypeColor';
const NUMERIC_BACKGROUND_MARKER = 'quentNumericBackground';
const NUMERIC_TEXT_MARKER = 'quentNumericText';
const STATISTIC_TITLE_MARKER = 'quentStatisticTitle';
const COLUMN_REORDER_MARKER = 'quentColumnReorder';
const COLUMN_REORDER_ATTRIBUTE = 'data-quent-column-reorder';
const COLUMN_HIGHLIGHT_MARKER = 'quentColumnHighlight';
const COLUMN_HIGHLIGHT_BACKGROUND_MARKER = 'quentColumnHighlightBackground';
const DRAG_DISTANCE_THRESHOLD_PX = 4;

interface PerspectiveCellMetadata {
  type: 'row_header' | 'column_header' | 'corner' | 'body';
  value: unknown;
  user?: unknown;
  row_header_x?: number;
  column_header?: unknown[];
}

export interface PerspectiveColorScale {
  ranges: ReadonlyMap<string, ScaleRange>;
  scaleType: ScaleType;
  palette: ContinuousPaletteName;
  darkMode: boolean;
}

export function computePerspectiveLeafRanges(
  columnsData: Readonly<Record<string, ReadonlyArray<unknown>>>,
  columns: readonly string[],
  groupDepth: number
): Map<string, ScaleRange> {
  const rowPaths = groupDepth > 0 ? (columnsData.__ROW_PATH__ ?? []) : undefined;
  const leafIndices = rowPaths
    ? rowPaths.flatMap((path, index) =>
        Array.isArray(path) && path.length === groupDepth ? [index] : []
      )
    : undefined;

  const ranges = new Map<string, ScaleRange>();
  for (const column of columns) {
    const columnValues = columnsData[column];
    if (!columnValues) {
      continue;
    }
    const values: number[] = [];
    if (leafIndices) {
      for (const index of leafIndices) {
        const value = columnValues[index];
        if (typeof value === 'number' && Number.isFinite(value)) {
          values.push(value);
        }
      }
    } else {
      for (const value of columnValues) {
        if (typeof value === 'number' && Number.isFinite(value)) {
          values.push(value);
        }
      }
    }
    if (values.length > 0) {
      ranges.set(column, computeScaleRange(values));
    }
  }
  return ranges;
}

export function getPerspectiveCellColumn(
  metadata: PerspectiveCellMetadata,
  groupBy: readonly string[]
): string | undefined {
  if (metadata.type === 'row_header') {
    return groupBy[(metadata.row_header_x ?? 0) - 1];
  }
  const columnHeader = metadata.column_header;
  return columnHeader?.[columnHeader.length - 1]?.toString();
}

function clearOperatorTypeColor(cell: HTMLTableCellElement) {
  if (cell.dataset[OPERATOR_TYPE_COLOR_MARKER] === 'true') {
    cell.style.removeProperty('color');
    delete cell.dataset[OPERATOR_TYPE_COLOR_MARKER];
  }
}

function clearNumericBackground(cell: HTMLTableCellElement) {
  if (cell.dataset[NUMERIC_BACKGROUND_MARKER] === 'true') {
    cell.style.removeProperty('background-color');
    cell.style.removeProperty('background-clip');
    delete cell.dataset[NUMERIC_BACKGROUND_MARKER];
  }
}

function setColumnHighlight(cell: HTMLTableCellElement, active: boolean) {
  if (active) {
    if (cell.dataset[COLUMN_HIGHLIGHT_MARKER] !== 'true') {
      cell.dataset[COLUMN_HIGHLIGHT_BACKGROUND_MARKER] = cell.style.backgroundImage;
    }
    cell.style.backgroundImage =
      'linear-gradient(hsl(var(--primary) / 0.07), hsl(var(--primary) / 0.07))';
    cell.dataset[COLUMN_HIGHLIGHT_MARKER] = 'true';
  } else if (cell.dataset[COLUMN_HIGHLIGHT_MARKER] === 'true') {
    cell.style.backgroundImage = cell.dataset[COLUMN_HIGHLIGHT_BACKGROUND_MARKER] ?? '';
    delete cell.dataset[COLUMN_HIGHLIGHT_MARKER];
    delete cell.dataset[COLUMN_HIGHLIGHT_BACKGROUND_MARKER];
  }
}

export function setPerspectiveCellBackground(
  cell: HTMLTableCellElement,
  background: string | undefined
) {
  if (!background) {
    clearNumericBackground(cell);
    return;
  }
  cell.style.backgroundColor = background;
  cell.style.backgroundClip = 'padding-box';
  cell.dataset[NUMERIC_BACKGROUND_MARKER] = 'true';
}

export function getPerspectiveCellBackground(
  metadata: PerspectiveCellMetadata,
  groupBy: readonly string[],
  colorScale: PerspectiveColorScale
): string | undefined {
  const value = typeof metadata.user === 'number' ? metadata.user : metadata.value;
  if (metadata.type !== 'body' || typeof value !== 'number') {
    return undefined;
  }
  const column = getPerspectiveCellColumn(metadata, groupBy);
  const range = column ? colorScale.ranges.get(column) : undefined;
  if (!range) {
    return undefined;
  }
  if (range.min === range.max) {
    return continuousColor(1, colorScale.palette, colorScale.darkMode);
  }
  return gradientBg(value, range, colorScale.scaleType, colorScale.palette, colorScale.darkMode);
}

export function getPerspectiveCellText(
  metadata: PerspectiveCellMetadata,
  groupBy: readonly string[],
  formatNumericValue: (value: number, column: string) => string
): string | undefined {
  const value = typeof metadata.user === 'number' ? metadata.user : metadata.value;
  if (metadata.type !== 'body' || typeof value !== 'number') {
    return undefined;
  }
  const column = getPerspectiveCellColumn(metadata, groupBy);
  return column ? formatNumericValue(value, column) : undefined;
}

function getHeaderLabelTarget(cell: HTMLTableCellElement): HTMLElement {
  for (const child of cell.children) {
    if (
      child instanceof HTMLElement &&
      child.tagName === 'SPAN' &&
      !child.classList.contains('rt-column-resize')
    ) {
      return child;
    }
  }
  return cell;
}

function styleStatisticTitle(cell: HTMLTableCellElement, metadata: PerspectiveCellMetadata) {
  const column = getPerspectiveCellColumn(metadata, []);
  if (column) {
    const label = displayPerspectiveColumnName(column);
    if (label !== column) {
      getHeaderLabelTarget(cell).textContent = label;
      cell.title = column;
      cell.dataset[STATISTIC_TITLE_MARKER] = 'true';
      return;
    }
  }

  if (cell.dataset[STATISTIC_TITLE_MARKER] === 'true') {
    cell.removeAttribute('title');
    delete cell.dataset[STATISTIC_TITLE_MARKER];
  }
}

function clearStatisticTitle(cell: HTMLTableCellElement) {
  if (cell.dataset[STATISTIC_TITLE_MARKER] === 'true') {
    getHeaderLabelTarget(cell).textContent = cell.title;
    cell.removeAttribute('title');
    delete cell.dataset[STATISTIC_TITLE_MARKER];
  }
}

function clearColumnReorder(cell: HTMLTableCellElement) {
  if (cell.dataset[COLUMN_REORDER_MARKER] !== undefined) {
    cell.removeAttribute('draggable');
    cell.style.removeProperty('cursor');
    delete cell.dataset[COLUMN_REORDER_MARKER];
  }
}

export interface PerspectiveCellStyleHandle {
  restyle: () => void;
  fitColumnsToContent: () => Promise<void>;
  dispose: () => void;
}

export function installPerspectiveCellStyles(
  viewer: HTMLPerspectiveViewerElement,
  getGroupBy: () => readonly string[],
  getColumns: () => readonly string[],
  onReorderColumn: (
    draggedColumn: string,
    targetColumn: string,
    position: PerspectiveDropPosition
  ) => void,
  resolveOperatorTypeColor: (value: string) => string,
  formatNumericValue: (value: number, column: string) => string,
  getColorScale: () => PerspectiveColorScale,
  onHoverColumn: (column: string | null) => void
): PerspectiveCellStyleHandle | undefined {
  const plugin = viewer.getPlugin('Datagrid') as
    HTMLPerspectiveViewerDatagridPluginElement | undefined;
  const table = plugin?.regular_table;
  if (!table) {
    return undefined;
  }

  let draggedColumn: string | undefined;
  let draggedCell: HTMLTableCellElement | undefined;
  let draggedCellOpacity = '';
  let dropTarget: HTMLTableCellElement | undefined;
  let dropTargetPosition: PerspectiveDropPosition | undefined;
  let dropTargetShadow = '';
  let didDrag = false;
  let pressedResizeHandle = false;
  let pressedHeader: HTMLTableCellElement | undefined;
  let pressOrigin: { x: number; y: number } | undefined;
  let replayingHeaderPress = false;
  let hoveredColumn: string | undefined;

  const clearDropTarget = () => {
    if (dropTarget) {
      dropTarget.style.boxShadow = dropTargetShadow;
    }
    dropTarget = undefined;
    dropTargetPosition = undefined;
    dropTargetShadow = '';
  };

  const resetDrag = () => {
    clearDropTarget();
    if (draggedCell) {
      draggedCell.style.opacity = draggedCellOpacity;
    }
    draggedColumn = undefined;
    draggedCell = undefined;
    draggedCellOpacity = '';
  };

  const getTargetElement = (event: Event): Element | undefined => {
    const target = event.composedPath()[0] ?? event.target;
    return target instanceof Element ? target : undefined;
  };

  const isResizeHandle = (event: Event): boolean =>
    Boolean(getTargetElement(event)?.closest('.rt-column-resize'));

  const getHeader = (event: Event): HTMLTableCellElement | undefined => {
    const header = getTargetElement(event)?.closest<HTMLTableCellElement>(
      `th[${COLUMN_REORDER_ATTRIBUTE}]`
    );
    return header && table.contains(header) ? header : undefined;
  };

  const getColumn = (cell: HTMLTableCellElement) => cell.dataset[COLUMN_REORDER_MARKER];

  const getCell = (target: EventTarget | null): HTMLTableCellElement | undefined => {
    if (!(target instanceof Element)) {
      return undefined;
    }
    const cell = target.closest<HTMLTableCellElement>('th, td');
    return cell && table.contains(cell) ? cell : undefined;
  };

  const getHoverColumn = (cell: HTMLTableCellElement | undefined): string | undefined => {
    if (!cell) {
      return undefined;
    }
    const metadata = table.getMeta(cell) as PerspectiveCellMetadata | undefined;
    if (metadata?.type !== 'column_header') {
      return undefined;
    }
    const column = getPerspectiveCellColumn(metadata, getGroupBy());
    return column && getColumns().includes(column) ? column : undefined;
  };

  const getDropPosition = (
    event: DragEvent,
    cell: HTMLTableCellElement
  ): PerspectiveDropPosition => {
    const rect = cell.getBoundingClientRect();
    return event.clientX - rect.left < rect.width / 2 ? 'before' : 'after';
  };

  const showDropTarget = (cell: HTMLTableCellElement, position: PerspectiveDropPosition) => {
    if (dropTarget !== cell) {
      clearDropTarget();
      dropTarget = cell;
      dropTargetShadow = cell.style.boxShadow;
    }
    dropTargetPosition = position;
    const indicator =
      position === 'before'
        ? 'inset 3px 0 0 hsl(var(--primary))'
        : 'inset -3px 0 0 hsl(var(--primary))';
    cell.style.boxShadow = [dropTargetShadow, indicator].filter(Boolean).join(', ');
  };

  const onDragStart = (event: DragEvent) => {
    if (pressedResizeHandle || isResizeHandle(event)) {
      event.preventDefault();
      return;
    }
    const cell = getHeader(event);
    const column = cell ? getColumn(cell) : undefined;
    if (!cell || !column) {
      return;
    }
    didDrag = true;
    draggedColumn = column;
    draggedCell = cell;
    draggedCellOpacity = cell.style.opacity;
    cell.style.opacity = '0.5';
    if (event.dataTransfer) {
      event.dataTransfer.effectAllowed = 'move';
      event.dataTransfer.setData('text/plain', column);
    }
  };

  const onDragOver = (event: DragEvent) => {
    const cell = getHeader(event);
    const column = cell ? getColumn(cell) : undefined;
    if (!cell || !column || !draggedColumn || column === draggedColumn) {
      clearDropTarget();
      return;
    }
    event.preventDefault();
    showDropTarget(cell, getDropPosition(event, cell));
    if (event.dataTransfer) {
      event.dataTransfer.dropEffect = 'move';
    }
  };

  const onDragLeave = (event: DragEvent) => {
    const cell = getHeader(event);
    const related = event.relatedTarget;
    if (cell && (!(related instanceof Node) || !cell.contains(related))) {
      clearDropTarget();
    }
  };

  const onDrop = (event: DragEvent) => {
    const cell = getHeader(event);
    const targetColumn = cell ? getColumn(cell) : undefined;
    if (cell && targetColumn && draggedColumn && draggedColumn !== targetColumn) {
      event.preventDefault();
      onReorderColumn(
        draggedColumn,
        targetColumn,
        dropTarget === cell && dropTargetPosition
          ? dropTargetPosition
          : getDropPosition(event, cell)
      );
    }
    resetDrag();
  };

  const onPointerDown = (event: PointerEvent) => {
    if (replayingHeaderPress || event.button !== 0) {
      return;
    }
    if (isResizeHandle(event)) {
      pressedResizeHandle = true;
      pressedHeader = undefined;
      pressOrigin = undefined;
      return;
    }
    const header = getHeader(event);
    if (!header) {
      return;
    }
    pressedResizeHandle = false;
    didDrag = false;
    pressedHeader = header;
    pressOrigin = { x: event.clientX, y: event.clientY };
    event.stopImmediatePropagation();
  };

  const onMouseDown = (event: MouseEvent) => {
    if (replayingHeaderPress || event.button !== 0) {
      return;
    }
    if (isResizeHandle(event)) {
      pressedResizeHandle = true;
      pressedHeader = undefined;
      pressOrigin = undefined;
      return;
    }
    const header = getHeader(event);
    if (!header) {
      return;
    }
    if (pressedHeader !== header) {
      pressedResizeHandle = false;
      didDrag = false;
      pressedHeader = header;
      pressOrigin = { x: event.clientX, y: event.clientY };
    }
    event.stopImmediatePropagation();
  };

  const onPressMove = (event: MouseEvent) => {
    if (
      !pressOrigin ||
      didDrag ||
      Math.hypot(event.clientX - pressOrigin.x, event.clientY - pressOrigin.y) <
        DRAG_DISTANCE_THRESHOLD_PX
    ) {
      return;
    }
    didDrag = true;
  };

  const onPointerCancel = () => {
    pressedResizeHandle = false;
    pressedHeader = undefined;
    pressOrigin = undefined;
  };

  const onClick = (event: MouseEvent) => {
    if (event.button !== 0) {
      return;
    }
    if (pressedResizeHandle || isResizeHandle(event)) {
      pressedResizeHandle = false;
      pressedHeader = undefined;
      pressOrigin = undefined;
      return;
    }
    const header = getHeader(event);
    if (!header) {
      pressedHeader = undefined;
      pressOrigin = undefined;
      return;
    }

    event.preventDefault();
    event.stopImmediatePropagation();
    const movedPastThreshold =
      pressOrigin !== undefined &&
      Math.hypot(event.clientX - pressOrigin.x, event.clientY - pressOrigin.y) >=
        DRAG_DISTANCE_THRESHOLD_PX;
    const switchedHeaders = pressedHeader !== undefined && pressedHeader !== header;
    const suppressSort = didDrag || movedPastThreshold || switchedHeaders;
    didDrag = false;
    pressedHeader = undefined;
    pressOrigin = undefined;
    if (suppressSort) {
      return;
    }

    const pressInit: PointerEventInit = {
      bubbles: true,
      cancelable: true,
      composed: true,
      button: 0,
      buttons: 1,
      clientX: event.clientX,
      clientY: event.clientY,
      ctrlKey: event.ctrlKey,
      shiftKey: event.shiftKey,
      altKey: event.altKey,
      metaKey: event.metaKey,
    };
    const pointerDown =
      typeof PointerEvent === 'function'
        ? new PointerEvent('pointerdown', pressInit)
        : new MouseEvent('pointerdown', pressInit);
    const mouseDown = new MouseEvent('mousedown', pressInit);
    Object.defineProperty(pointerDown, 'which', { value: 1 });
    Object.defineProperty(mouseDown, 'which', { value: 1 });
    replayingHeaderPress = true;
    try {
      header.dispatchEvent(pointerDown);
      header.dispatchEvent(mouseDown);
    } finally {
      replayingHeaderPress = false;
    }
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape' && draggedColumn) {
      event.preventDefault();
      resetDrag();
    }
  };

  const applyColumnHighlight = (groupBy?: readonly string[]) => {
    const resolvedGroupBy = hoveredColumn !== undefined ? (groupBy ?? getGroupBy()) : undefined;
    for (const cell of table.querySelectorAll<HTMLTableCellElement>(
      'thead th, tbody th, tbody td'
    )) {
      if (hoveredColumn === undefined) {
        if (cell.dataset[COLUMN_HIGHLIGHT_MARKER] === 'true') {
          setColumnHighlight(cell, false);
        }
        continue;
      }

      const metadata = table.getMeta(cell) as PerspectiveCellMetadata | undefined;
      const column =
        metadata && resolvedGroupBy
          ? getPerspectiveCellColumn(metadata, resolvedGroupBy)
          : undefined;
      setColumnHighlight(
        cell,
        metadata?.type !== 'row_header' && metadata?.type !== 'corner' && column === hoveredColumn
      );
    }
  };

  const setHoveredColumn = (column: string | undefined) => {
    if (hoveredColumn === column) {
      return;
    }
    hoveredColumn = column;
    applyColumnHighlight();
    onHoverColumn(column ?? null);
  };

  const onPointerOver = (event: PointerEvent) => {
    setHoveredColumn(getHoverColumn(getCell(getTargetElement(event) ?? null)));
  };

  const onPointerOut = (event: PointerEvent) => {
    const relatedColumn = getHoverColumn(getCell(event.relatedTarget));
    if (relatedColumn !== hoveredColumn) {
      setHoveredColumn(relatedColumn);
    }
  };

  // Fast cursor exits, window focus loss, or tab switches can skip table pointerout.
  const onDocumentPointerOut = (event: PointerEvent) => {
    if (event.relatedTarget == null) {
      setHoveredColumn(undefined);
    }
  };

  const onWindowBlur = () => {
    onPointerCancel();
    setHoveredColumn(undefined);
  };

  const onVisibilityChange = () => {
    if (document.visibilityState !== 'visible') {
      setHoveredColumn(undefined);
    }
  };

  // Attach press/click capture listeners directly on `table` inside the datagrid ShadowRoot;
  // listeners on `window` see `event.target` retargeted to the shadow host instead of `<th>`.
  table.addEventListener('pointerdown', onPointerDown, true);
  table.addEventListener('mousedown', onMouseDown, true);
  table.addEventListener('click', onClick, true);
  table.addEventListener('dragstart', onDragStart);
  table.addEventListener('dragover', onDragOver);
  table.addEventListener('dragleave', onDragLeave);
  table.addEventListener('drop', onDrop);
  table.addEventListener('dragend', resetDrag);
  table.addEventListener('pointerover', onPointerOver);
  table.addEventListener('pointerout', onPointerOut);
  document.addEventListener('pointerout', onDocumentPointerOut);
  document.addEventListener('visibilitychange', onVisibilityChange);
  window.addEventListener('blur', onWindowBlur);
  window.addEventListener('pointermove', onPressMove, { passive: true });
  window.addEventListener('mousemove', onPressMove, { passive: true });
  window.addEventListener('pointercancel', onPointerCancel);
  window.addEventListener('keydown', onKeyDown);

  const restyle = () => {
    const groupBy = getGroupBy();
    const columns = new Set(getColumns());
    if (hoveredColumn !== undefined && !columns.has(hoveredColumn)) {
      hoveredColumn = undefined;
      onHoverColumn(null);
    }
    const colorScale = getColorScale();
    for (const cell of table.querySelectorAll<HTMLTableCellElement>(
      'thead th, tbody th, tbody td'
    )) {
      const metadata = table.getMeta(cell) as PerspectiveCellMetadata | undefined;
      const column = metadata ? getPerspectiveCellColumn(metadata, groupBy) : undefined;
      const rawValue = metadata?.user ?? metadata?.value;
      const operatorType = rawValue == null ? '' : String(rawValue);
      if (
        metadata &&
        metadata.type === 'row_header' &&
        OPERATOR_TYPE_COLUMNS.has(column ?? '') &&
        operatorType.length > 0
      ) {
        cell.style.color = `color-mix(in srgb, ${resolveOperatorTypeColor(
          operatorType
        )} 75%, hsl(var(--muted-foreground)))`;
        cell.dataset[OPERATOR_TYPE_COLOR_MARKER] = 'true';
      } else {
        clearOperatorTypeColor(cell);
      }

      const background = metadata
        ? getPerspectiveCellBackground(metadata, groupBy, colorScale)
        : undefined;
      setPerspectiveCellBackground(cell, background);
      setColumnHighlight(
        cell,
        hoveredColumn !== undefined &&
          metadata?.type !== 'row_header' &&
          metadata?.type !== 'corner' &&
          column === hoveredColumn
      );

      const text = metadata
        ? getPerspectiveCellText(metadata, groupBy, formatNumericValue)
        : undefined;
      if (text !== undefined) {
        cell.textContent = text;
        cell.dataset[NUMERIC_TEXT_MARKER] = 'true';
      } else {
        delete cell.dataset[NUMERIC_TEXT_MARKER];
      }

      if (metadata?.type === 'column_header') {
        styleStatisticTitle(cell, metadata);
      }

      if (metadata?.type === 'column_header' && column && columns.has(column)) {
        cell.draggable = true;
        cell.style.cursor = 'grab';
        cell.dataset[COLUMN_REORDER_MARKER] = column;
      } else {
        clearColumnReorder(cell);
      }
    }
  };

  const unsubscribe = table.addStyleListener(restyle);
  restyle();

  return {
    restyle,
    fitColumnsToContent: async () => {
      table.resetAutoSize();
      await table.draw();
    },
    dispose: () => {
      unsubscribe();
      resetDrag();
      onPointerCancel();
      table.removeEventListener('pointerdown', onPointerDown, true);
      table.removeEventListener('mousedown', onMouseDown, true);
      table.removeEventListener('click', onClick, true);
      table.removeEventListener('dragstart', onDragStart);
      table.removeEventListener('dragover', onDragOver);
      table.removeEventListener('dragleave', onDragLeave);
      table.removeEventListener('drop', onDrop);
      table.removeEventListener('dragend', resetDrag);
      table.removeEventListener('pointerover', onPointerOver);
      table.removeEventListener('pointerout', onPointerOut);
      document.removeEventListener('pointerout', onDocumentPointerOut);
      document.removeEventListener('visibilitychange', onVisibilityChange);
      window.removeEventListener('blur', onWindowBlur);
      window.removeEventListener('pointermove', onPressMove);
      window.removeEventListener('mousemove', onPressMove);
      window.removeEventListener('pointercancel', onPointerCancel);
      window.removeEventListener('keydown', onKeyDown);
      for (const cell of table.querySelectorAll<HTMLTableCellElement>(
        'thead th, tbody th, tbody td'
      )) {
        clearOperatorTypeColor(cell);
        clearNumericBackground(cell);
        setColumnHighlight(cell, false);
        if (cell.dataset[NUMERIC_TEXT_MARKER] === 'true') {
          const metadata = table.getMeta(cell) as PerspectiveCellMetadata | undefined;
          cell.textContent = (metadata?.user ?? metadata?.value)?.toString() ?? '';
          delete cell.dataset[NUMERIC_TEXT_MARKER];
        }
        clearStatisticTitle(cell);
        clearColumnReorder(cell);
      }
      if (hoveredColumn !== undefined) {
        hoveredColumn = undefined;
        onHoverColumn(null);
      }
    },
  };
}
