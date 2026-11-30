// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { HTMLPerspectiveViewerElement } from '@perspective-dev/viewer';
import type { HTMLPerspectiveViewerDatagridPluginElement } from '@perspective-dev/viewer-datagrid';
import { gradientBg } from '@quent/components';
import {
  computeScaleRange,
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
  rows: ReadonlyArray<Record<string, unknown>>,
  columns: readonly string[],
  groupDepth: number
): Map<string, ScaleRange> {
  const leafRows =
    groupDepth === 0
      ? rows
      : rows.filter(row => {
          const path = row.__ROW_PATH__;
          return Array.isArray(path) && path.length === groupDepth;
        });
  const valuesByColumn = new Map(columns.map(column => [column, [] as number[]]));
  for (const row of leafRows) {
    for (const column of columns) {
      const value = row[column];
      if (typeof value === 'number' && Number.isFinite(value)) {
        valuesByColumn.get(column)!.push(value);
      }
    }
  }
  return new Map(
    [...valuesByColumn]
      .filter((entry): entry is [string, number[]] => entry[1].length > 0)
      .map(([column, values]) => [column, computeScaleRange(values)])
  );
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
  return range
    ? gradientBg(value, range, colorScale.scaleType, colorScale.palette, colorScale.darkMode)
    : undefined;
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

function styleStatisticTitle(cell: HTMLTableCellElement, metadata: PerspectiveCellMetadata) {
  const column = getPerspectiveCellColumn(metadata, []);
  if (column) {
    const label = displayPerspectiveColumnName(column);
    if (label !== column) {
      cell.textContent = label;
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
    cell.textContent = cell.title;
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
  let replayingMouseDown = false;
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

  const getHeader = (event: Event): HTMLTableCellElement | undefined => {
    const target = event.target;
    if (!(target instanceof Element)) {
      return undefined;
    }
    const header = target.closest<HTMLTableCellElement>(`th[${COLUMN_REORDER_ATTRIBUTE}]`);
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
    if (metadata?.type !== 'column_header' && metadata?.type !== 'body') {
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

  const onMouseDown = (event: MouseEvent) => {
    if (replayingMouseDown || event.button !== 0 || !getHeader(event)) {
      return;
    }
    didDrag = false;
    event.stopImmediatePropagation();
  };

  const onClick = (event: MouseEvent) => {
    const header = getHeader(event);
    if (!header || event.button !== 0) {
      return;
    }

    event.preventDefault();
    event.stopImmediatePropagation();
    if (didDrag) {
      didDrag = false;
      return;
    }

    const mouseDown = new MouseEvent('mousedown', {
      bubbles: true,
      cancelable: true,
      composed: true,
      button: 0,
      buttons: 1,
      ctrlKey: event.ctrlKey,
      shiftKey: event.shiftKey,
      altKey: event.altKey,
      metaKey: event.metaKey,
    });
    Object.defineProperty(mouseDown, 'which', { value: 1 });
    replayingMouseDown = true;
    try {
      header.dispatchEvent(mouseDown);
    } finally {
      replayingMouseDown = false;
    }
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape' && draggedColumn) {
      event.preventDefault();
      resetDrag();
    }
  };

  const setHoveredColumn = (column: string | undefined) => {
    if (hoveredColumn === column) {
      return;
    }
    hoveredColumn = column;
    onHoverColumn(column ?? null);
    restyle();
  };

  const onPointerOver = (event: PointerEvent) => {
    setHoveredColumn(getHoverColumn(getCell(event.target)));
  };

  const onPointerOut = (event: PointerEvent) => {
    const relatedColumn = getHoverColumn(getCell(event.relatedTarget));
    if (relatedColumn !== hoveredColumn) {
      setHoveredColumn(relatedColumn);
    }
  };

  table.addEventListener('dragstart', onDragStart);
  table.addEventListener('dragover', onDragOver);
  table.addEventListener('dragleave', onDragLeave);
  table.addEventListener('drop', onDrop);
  table.addEventListener('dragend', resetDrag);
  table.addEventListener('pointerover', onPointerOver);
  table.addEventListener('pointerout', onPointerOut);
  window.addEventListener('mousedown', onMouseDown, true);
  window.addEventListener('click', onClick, true);
  window.addEventListener('keydown', onKeyDown);

  const restyle = () => {
    const groupBy = getGroupBy();
    const columns = new Set(getColumns());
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
        ? getPerspectiveCellBackground(metadata, groupBy, getColorScale())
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
    dispose: () => {
      unsubscribe();
      resetDrag();
      table.removeEventListener('dragstart', onDragStart);
      table.removeEventListener('dragover', onDragOver);
      table.removeEventListener('dragleave', onDragLeave);
      table.removeEventListener('drop', onDrop);
      table.removeEventListener('dragend', resetDrag);
      table.removeEventListener('pointerover', onPointerOver);
      table.removeEventListener('pointerout', onPointerOut);
      window.removeEventListener('mousedown', onMouseDown, true);
      window.removeEventListener('click', onClick, true);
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
