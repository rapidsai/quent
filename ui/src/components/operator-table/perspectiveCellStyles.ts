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
import { displayPerspectiveColumnName } from './perspectiveControls';

const OPERATOR_TYPE_COLUMNS = new Set(['Logical Operator Type', 'Physical Operator Type']);
const OPERATOR_TYPE_COLOR_MARKER = 'quentOperatorTypeColor';
const NUMERIC_BACKGROUND_MARKER = 'quentNumericBackground';
const NUMERIC_TEXT_MARKER = 'quentNumericText';
const STATISTIC_TITLE_MARKER = 'quentStatisticTitle';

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

export interface PerspectiveCellStyleHandle {
  restyle: () => void;
  dispose: () => void;
}

export function installPerspectiveCellStyles(
  viewer: HTMLPerspectiveViewerElement,
  getGroupBy: () => readonly string[],
  resolveOperatorTypeColor: (value: string) => string,
  formatNumericValue: (value: number, column: string) => string,
  getColorScale: () => PerspectiveColorScale
): PerspectiveCellStyleHandle | undefined {
  const plugin = viewer.getPlugin('Datagrid') as
    HTMLPerspectiveViewerDatagridPluginElement | undefined;
  const table = plugin?.regular_table;
  if (!table) {
    return undefined;
  }

  const restyle = () => {
    const groupBy = getGroupBy();
    for (const cell of table.querySelectorAll<HTMLTableCellElement>(
      'thead th, tbody th, tbody td'
    )) {
      const metadata = table.getMeta(cell) as PerspectiveCellMetadata | undefined;
      const column = metadata ? getPerspectiveCellColumn(metadata, groupBy) : undefined;
      const rawValue = metadata?.user ?? metadata?.value;
      if (
        metadata &&
        metadata.type !== 'column_header' &&
        OPERATOR_TYPE_COLUMNS.has(column ?? '') &&
        typeof rawValue === 'string' &&
        rawValue.length > 0
      ) {
        cell.style.color = resolveOperatorTypeColor(rawValue);
        cell.dataset[OPERATOR_TYPE_COLOR_MARKER] = 'true';
      } else {
        clearOperatorTypeColor(cell);
      }

      const background = metadata
        ? getPerspectiveCellBackground(metadata, groupBy, getColorScale())
        : undefined;
      setPerspectiveCellBackground(cell, background);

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
    }
  };

  const unsubscribe = table.addStyleListener(restyle);
  restyle();

  return {
    restyle,
    dispose: () => {
      unsubscribe();
      for (const cell of table.querySelectorAll<HTMLTableCellElement>(
        'thead th, tbody th, tbody td'
      )) {
        clearOperatorTypeColor(cell);
        clearNumericBackground(cell);
        if (cell.dataset[NUMERIC_TEXT_MARKER] === 'true') {
          const metadata = table.getMeta(cell) as PerspectiveCellMetadata | undefined;
          cell.textContent = (metadata?.user ?? metadata?.value)?.toString() ?? '';
          delete cell.dataset[NUMERIC_TEXT_MARKER];
        }
        clearStatisticTitle(cell);
      }
    },
  };
}
