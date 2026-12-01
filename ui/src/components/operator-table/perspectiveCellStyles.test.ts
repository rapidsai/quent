// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { fireEvent } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { gradientBg } from '@quent/components';
import { computeScaleRange, continuousColor, SCALE_TYPE } from '@quent/utils';
import {
  computePerspectiveLeafRanges,
  getPerspectiveCellBackground,
  getPerspectiveCellColumn,
  getPerspectiveCellText,
  installPerspectiveCellStyles,
  setPerspectiveCellBackground,
} from './perspectiveCellStyles';

describe('Perspective cell styles', () => {
  it('computes ranges from leaf rows instead of Perspective subtotal rows', () => {
    const ranges = computePerspectiveLeafRanges(
      {
        __ROW_PATH__: [[], ['worker-0'], ['worker-0', 'scan'], ['worker-0', 'join']],
        rows: [1_000, 800, 10, 20],
      },
      ['rows'],
      2
    );

    expect(ranges.get('rows')).toEqual(computeScaleRange([10, 20]));
  });

  it('uses flat column values when there is no grouping', () => {
    const ranges = computePerspectiveLeafRanges({ rows: [42, null, 84] }, ['rows'], 0);

    expect(ranges.get('rows')).toEqual(computeScaleRange([42, 84]));
  });

  it('maps row headers to their group-by field', () => {
    const groupBy = ['Worker', 'Plan', 'Physical Operator Type'];

    expect(
      getPerspectiveCellColumn({ type: 'row_header', value: 'Scan', row_header_x: 3 }, groupBy)
    ).toBe('Physical Operator Type');
  });

  it('colors operator-type group text with the shared operator palette', () => {
    const table = document.createElement('table');
    const row = table.createTBody().insertRow();
    const workerCell = document.createElement('th');
    const operatorTypeCell = document.createElement('th');
    const bodyCell = document.createElement('td');
    row.append(workerCell, operatorTypeCell, bodyCell);
    const metadata = new Map([
      [workerCell, { type: 'row_header', value: 'worker-0', row_header_x: 1 }],
      [
        operatorTypeCell,
        {
          type: 'row_header',
          value: { toString: (): string => 'Scan' },
          row_header_x: 2,
        },
      ],
      [
        bodyCell,
        {
          type: 'body',
          value: 'Scan',
          column_header: ['Physical Operator Type'],
        },
      ],
    ]);
    Object.assign(table, {
      getMeta: (cell: HTMLTableCellElement) => metadata.get(cell),
      addStyleListener: () => vi.fn(),
    });
    const resolveOperatorTypeColor = vi.fn(() => 'red');
    const handle = installPerspectiveCellStyles(
      { getPlugin: () => ({ regular_table: table }) } as never,
      () => ['Worker', 'Physical Operator Type'],
      () => [],
      vi.fn(),
      resolveOperatorTypeColor,
      value => String(value),
      () => ({
        ranges: new Map(),
        scaleType: SCALE_TYPE.LINEAR,
        palette: 'blue',
        darkMode: false,
      }),
      vi.fn()
    );

    expect(workerCell.style.color).toBe('');
    expect(operatorTypeCell.style.color).toBe(
      'color-mix(in srgb, red 75%, hsl(var(--muted-foreground)))'
    );
    expect(operatorTypeCell.style.backgroundColor).toBe('');
    expect(bodyCell.style.color).toBe('');
    expect(resolveOperatorTypeColor).toHaveBeenCalledOnce();
    expect(resolveOperatorTypeColor).toHaveBeenCalledWith('Scan');

    handle?.dispose();
    expect(operatorTypeCell.style.color).toBe('');
  });

  it('uses the leaf column header for body cells', () => {
    expect(
      getPerspectiveCellColumn(
        {
          type: 'body',
          value: 42,
          column_header: ['Worker 0', 'rows'],
        },
        []
      )
    ).toBe('rows');
  });

  it('uses the shared Quent gradient for numeric body cells', () => {
    const range = { min: 0, max: 10, logMin: 1 };
    const background = getPerspectiveCellBackground(
      {
        type: 'body',
        value: '5.00',
        user: 5,
        column_header: ['Statistic: rows'],
      },
      [],
      {
        ranges: new Map([['Statistic: rows', range]]),
        scaleType: SCALE_TYPE.LINEAR,
        palette: 'blue',
        darkMode: false,
      }
    );

    expect(background).toBe(gradientBg(5, range, SCALE_TYPE.LINEAR, 'blue', false));
  });

  it('colors the only value in a range as the maximum', () => {
    const background = getPerspectiveCellBackground(
      {
        type: 'body',
        value: '42',
        user: 42,
        column_header: ['rows'],
      },
      [],
      {
        ranges: new Map([['rows', { min: 42, logMin: 42, max: 42 }]]),
        scaleType: SCALE_TYPE.LINEAR,
        palette: 'blue',
        darkMode: false,
      }
    );

    expect(background).toBe(continuousColor(1, 'blue', false));
  });

  it('keeps native borders above custom cell backgrounds', () => {
    const cell = document.createElement('td');

    setPerspectiveCellBackground(cell, 'rgb(10, 20, 30)');
    expect(cell.style.backgroundColor).toBe('rgb(10, 20, 30)');
    expect(cell.style.backgroundClip).toBe('padding-box');

    setPerspectiveCellBackground(cell, undefined);
    expect(cell.style.backgroundColor).toBe('');
    expect(cell.style.backgroundClip).toBe('');
  });

  it('does not color headers or non-numeric body cells', () => {
    const colorScale = {
      ranges: new Map([['rows', { min: 0, max: 10, logMin: 1 }]]),
      scaleType: SCALE_TYPE.LINEAR,
      palette: 'blue' as const,
      darkMode: false,
    };

    expect(
      getPerspectiveCellBackground(
        { type: 'column_header', value: 5, column_header: ['rows'] },
        [],
        colorScale
      )
    ).toBeUndefined();
    expect(
      getPerspectiveCellBackground(
        { type: 'body', value: '-', column_header: ['rows'] },
        [],
        colorScale
      )
    ).toBeUndefined();
  });

  it('formats numeric body text with its source column', () => {
    expect(
      getPerspectiveCellText(
        {
          type: 'body',
          value: '8,237,168.00',
          user: 8_237_168,
          column_header: ['Statistic: rows'],
        },
        [],
        (value, column) => `${column}=${value}`
      )
    ).toBe('Statistic: rows=8237168');
  });

  it('leaves non-numeric and header text to Perspective', () => {
    const format = (value: number, column: string) => `${column}=${value}`;
    expect(
      getPerspectiveCellText({ type: 'body', value: '-', column_header: ['rows'] }, [], format)
    ).toBeUndefined();
    expect(
      getPerspectiveCellText(
        { type: 'column_header', value: 42, column_header: ['rows'] },
        [],
        format
      )
    ).toBeUndefined();
  });

  it('recomputes column widths after custom cell formatting', async () => {
    const table = document.createElement('table');
    const resetAutoSize = vi.fn();
    const draw = vi.fn().mockResolvedValue(undefined);
    Object.assign(table, {
      getMeta: vi.fn(),
      addStyleListener: () => vi.fn(),
      resetAutoSize,
      draw,
    });
    const handle = installPerspectiveCellStyles(
      { getPlugin: () => ({ regular_table: table }) } as never,
      () => [],
      () => [],
      vi.fn(),
      () => '',
      value => String(value),
      () => ({
        ranges: new Map(),
        scaleType: SCALE_TYPE.LINEAR,
        palette: 'blue',
        darkMode: false,
      }),
      vi.fn()
    );

    await handle?.fitColumnsToContent();

    expect(resetAutoSize).toHaveBeenCalledOnce();
    expect(draw).toHaveBeenCalledOnce();
    handle?.dispose();
  });

  it('highlights a hovered statistic column immediately without reformatting cells', () => {
    const table = document.createElement('table');
    const headerRow = table.createTHead().insertRow();
    const rowsHeader = document.createElement('th');
    const bytesHeader = document.createElement('th');
    headerRow.append(rowsHeader, bytesHeader);
    const bodyRow = table.createTBody().insertRow();
    const operatorCell = document.createElement('th');
    const rowsCell = document.createElement('td');
    const bytesCell = document.createElement('td');
    bodyRow.append(operatorCell, rowsCell, bytesCell);
    const metadata = new Map([
      [rowsHeader, { type: 'column_header', value: 'rows', column_header: ['rows'] }],
      [bytesHeader, { type: 'column_header', value: 'bytes', column_header: ['bytes'] }],
      [operatorCell, { type: 'row_header', value: 'Scan', row_header_x: 1 }],
      [rowsCell, { type: 'body', value: 10, column_header: ['rows'] }],
      [bytesCell, { type: 'body', value: 20, column_header: ['bytes'] }],
    ]);
    Object.assign(table, {
      getMeta: (cell: HTMLTableCellElement) => metadata.get(cell),
      addStyleListener: () => vi.fn(),
    });
    const resolveOperatorTypeColor = vi.fn(() => 'red');
    const formatNumericValue = vi.fn((value: number) => String(value));
    const getColorScale = vi.fn(() => ({
      ranges: new Map(),
      scaleType: SCALE_TYPE.LINEAR,
      palette: 'blue' as const,
      darkMode: false,
    }));
    const onHoverColumn = vi.fn();
    const handle = installPerspectiveCellStyles(
      { getPlugin: () => ({ regular_table: table }) } as never,
      () => ['Physical Operator Type'],
      () => ['rows', 'bytes'],
      vi.fn(),
      resolveOperatorTypeColor,
      formatNumericValue,
      getColorScale,
      onHoverColumn
    );

    resolveOperatorTypeColor.mockClear();
    formatNumericValue.mockClear();
    getColorScale.mockClear();

    fireEvent.pointerOver(rowsCell);
    expect(onHoverColumn).not.toHaveBeenCalled();
    expect(rowsCell.style.backgroundImage).toBe('');

    fireEvent.pointerOver(rowsHeader);
    expect(onHoverColumn).toHaveBeenLastCalledWith('rows');
    expect(rowsHeader.style.backgroundImage).toContain('linear-gradient');
    expect(rowsCell.style.backgroundImage).toContain('linear-gradient');
    expect(bytesHeader.style.backgroundImage).toBe('');
    expect(bytesCell.style.backgroundImage).toBe('');

    fireEvent.pointerOver(bytesHeader);
    expect(onHoverColumn).toHaveBeenLastCalledWith('bytes');
    expect(rowsHeader.style.backgroundImage).toBe('');
    expect(rowsCell.style.backgroundImage).toBe('');
    expect(bytesHeader.style.backgroundImage).toContain('linear-gradient');
    expect(bytesCell.style.backgroundImage).toContain('linear-gradient');

    fireEvent.pointerOut(bytesHeader, { relatedTarget: document.body });
    expect(onHoverColumn).toHaveBeenLastCalledWith(null);
    expect(bytesHeader.style.backgroundImage).toBe('');
    expect(bytesCell.style.backgroundImage).toBe('');

    expect(resolveOperatorTypeColor).not.toHaveBeenCalled();
    expect(formatNumericValue).not.toHaveBeenCalled();
    expect(getColorScale).not.toHaveBeenCalled();

    handle?.dispose();
  });

  it('clears hovered column state on document exit, window blur, tab hide, and column removal', () => {
    const table = document.createElement('table');
    const headerRow = table.createTHead().insertRow();
    const rowsHeader = document.createElement('th');
    headerRow.append(rowsHeader);
    const bodyRow = table.createTBody().insertRow();
    const rowsCell = bodyRow.insertCell();
    const metadata = new Map([
      [rowsHeader, { type: 'column_header', value: 'rows', column_header: ['rows'] }],
      [rowsCell, { type: 'body', value: 10, column_header: ['rows'] }],
    ]);
    Object.assign(table, {
      getMeta: (cell: HTMLTableCellElement) => metadata.get(cell),
      addStyleListener: () => vi.fn(),
    });
    let visibleColumns = ['rows'];
    const onHoverColumn = vi.fn();
    const handle = installPerspectiveCellStyles(
      { getPlugin: () => ({ regular_table: table }) } as never,
      () => [],
      () => visibleColumns,
      vi.fn(),
      () => '',
      value => String(value),
      () => ({
        ranges: new Map(),
        scaleType: SCALE_TYPE.LINEAR,
        palette: 'blue',
        darkMode: false,
      }),
      onHoverColumn
    );

    fireEvent.pointerOver(rowsHeader);
    expect(onHoverColumn).toHaveBeenLastCalledWith('rows');
    fireEvent.pointerOut(document, { relatedTarget: null });
    expect(onHoverColumn).toHaveBeenLastCalledWith(null);
    expect(rowsHeader.style.backgroundImage).toBe('');
    expect(rowsCell.style.backgroundImage).toBe('');

    fireEvent.pointerOver(rowsHeader);
    expect(onHoverColumn).toHaveBeenLastCalledWith('rows');
    fireEvent.blur(window);
    expect(onHoverColumn).toHaveBeenLastCalledWith(null);
    expect(rowsCell.style.backgroundImage).toBe('');

    const visibilitySpy = vi.spyOn(document, 'visibilityState', 'get');
    try {
      fireEvent.pointerOver(rowsHeader);
      expect(onHoverColumn).toHaveBeenLastCalledWith('rows');
      visibilitySpy.mockReturnValue('hidden');
      fireEvent(document, new Event('visibilitychange'));
      expect(onHoverColumn).toHaveBeenLastCalledWith(null);
      expect(rowsCell.style.backgroundImage).toBe('');
    } finally {
      visibilitySpy.mockRestore();
    }

    fireEvent.pointerOver(rowsHeader);
    expect(onHoverColumn).toHaveBeenLastCalledWith('rows');
    visibleColumns = [];
    handle?.restyle();
    expect(onHoverColumn).toHaveBeenLastCalledWith(null);
    expect(rowsCell.style.backgroundImage).toBe('');

    handle?.dispose();
  });

  it('reorders draggable data headers inside Shadow DOM without sorting on drag', () => {
    const shadowHost = document.createElement('div');
    const shadowRoot = shadowHost.attachShadow({ mode: 'open' });
    const table = document.createElement('table');
    const headerRow = table.createTHead().insertRow();
    const rowsHeader = document.createElement('th');
    const rowsLabel = document.createElement('span');
    rowsLabel.textContent = 'rows';
    rowsHeader.append(rowsLabel);
    const bytesHeader = document.createElement('th');
    const bytesLabel = document.createElement('span');
    bytesLabel.textContent = 'bytes';
    const bytesResizeHandle = document.createElement('span');
    bytesResizeHandle.className = 'rt-column-resize';
    bytesHeader.append(bytesLabel, bytesResizeHandle);
    headerRow.append(rowsHeader, bytesHeader);
    shadowRoot.append(table);
    document.body.append(shadowHost);
    const metadata = new Map([
      [rowsHeader, { type: 'column_header', value: 'rows', column_header: ['rows'] }],
      [bytesHeader, { type: 'column_header', value: 'bytes', column_header: ['bytes'] }],
    ]);
    const unsubscribe = vi.fn();
    Object.assign(table, {
      getMeta: (cell: HTMLTableCellElement) => metadata.get(cell),
      addStyleListener: () => unsubscribe,
    });
    const onReorderColumn = vi.fn();
    const onMouseSort = vi.fn();
    const onPointerSort = vi.fn();
    const onColumnResizeStart = vi.fn();
    table.addEventListener('mousedown', event => {
      const target = event.target;
      if (target instanceof HTMLElement && target.classList.contains('rt-column-resize')) {
        onColumnResizeStart();
        event.stopImmediatePropagation();
        return;
      }
      if (event.which === 1) {
        onMouseSort();
      }
    });
    table.addEventListener('pointerdown', event => {
      const target = event.target;
      if (target instanceof HTMLElement && target.classList.contains('rt-column-resize')) {
        return;
      }
      if (event.which === 1) {
        onPointerSort();
      }
    });
    const handle = installPerspectiveCellStyles(
      { getPlugin: () => ({ regular_table: table }) } as never,
      () => [],
      () => ['rows', 'bytes'],
      onReorderColumn,
      () => '',
      value => String(value),
      () => ({
        ranges: new Map(),
        scaleType: SCALE_TYPE.LINEAR,
        palette: 'blue',
        darkMode: false,
      }),
      vi.fn()
    );
    vi.spyOn(bytesHeader, 'getBoundingClientRect').mockReturnValue({
      left: 0,
      width: 100,
    } as DOMRect);
    const dataTransfer = {
      effectAllowed: 'none',
      dropEffect: 'none',
      setData: vi.fn(),
    } as unknown as DataTransfer;

    // Clean click without drag triggers sort on release, not on initial mousedown.
    expect(rowsHeader).toHaveAttribute('draggable', 'true');
    fireEvent.pointerDown(bytesLabel, { button: 0, clientX: 20, clientY: 10 });
    fireEvent.mouseDown(bytesLabel, { button: 0, clientX: 20, clientY: 10 });
    expect(onPointerSort).not.toHaveBeenCalled();
    expect(onMouseSort).not.toHaveBeenCalled();
    fireEvent.click(bytesLabel, { button: 0, clientX: 21, clientY: 10 });
    expect(onPointerSort).toHaveBeenCalledOnce();
    expect(onMouseSort).toHaveBeenCalledOnce();

    // HTML5 drag-and-drop reorders columns and never triggers sort.
    fireEvent.pointerDown(rowsLabel, { button: 0, clientX: 10, clientY: 10 });
    fireEvent.mouseDown(rowsLabel, { button: 0, clientX: 10, clientY: 10 });
    expect(onMouseSort).toHaveBeenCalledOnce();
    fireEvent.dragStart(rowsHeader, { dataTransfer });
    fireEvent.dragOver(bytesHeader, { clientX: 75, dataTransfer });
    expect(bytesHeader.style.boxShadow).toContain('inset -3px 0 0');
    fireEvent.drop(bytesHeader, { clientX: 75, dataTransfer });
    expect(onReorderColumn).toHaveBeenCalledWith('rows', 'bytes', 'after');
    expect(bytesHeader.style.boxShadow).toBe('');
    fireEvent.click(bytesLabel, { button: 0, clientX: 75, clientY: 10 });
    expect(onPointerSort).toHaveBeenCalledOnce();
    expect(onMouseSort).toHaveBeenCalledOnce();

    // Pointer movement >= threshold suppresses sort even if HTML5 dragstart never fired.
    fireEvent.pointerDown(bytesLabel, { button: 0, clientX: 20, clientY: 10 });
    fireEvent.mouseDown(bytesLabel, { button: 0, clientX: 20, clientY: 10 });
    fireEvent.mouseMove(window, { clientX: 30, clientY: 10 });
    fireEvent.click(bytesLabel, { button: 0, clientX: 20, clientY: 10 });
    expect(onPointerSort).toHaveBeenCalledOnce();
    expect(onMouseSort).toHaveBeenCalledOnce();

    // Dragging the column resize handle starts resize without dragging or sorting the column.
    fireEvent.pointerDown(bytesResizeHandle, { button: 0, clientX: 98, clientY: 10 });
    fireEvent.mouseDown(bytesResizeHandle, { button: 0, clientX: 98, clientY: 10 });
    expect(onColumnResizeStart).toHaveBeenCalledOnce();
    const resizeDragPrevented = !fireEvent.dragStart(bytesHeader, { dataTransfer });
    expect(resizeDragPrevented).toBe(true);
    fireEvent.click(bytesHeader, { button: 0, clientX: 130, clientY: 10 });
    expect(onPointerSort).toHaveBeenCalledOnce();
    expect(onMouseSort).toHaveBeenCalledOnce();

    // Subsequent clean click still sorts normally.
    fireEvent.pointerDown(bytesLabel, { button: 0, clientX: 20, clientY: 10 });
    fireEvent.mouseDown(bytesLabel, { button: 0, clientX: 20, clientY: 10 });
    fireEvent.click(bytesLabel, { button: 0, clientX: 20, clientY: 10 });
    expect(onPointerSort).toHaveBeenCalledTimes(2);
    expect(onMouseSort).toHaveBeenCalledTimes(2);

    handle?.dispose();
    shadowHost.remove();
    expect(unsubscribe).toHaveBeenCalledOnce();
    expect(rowsHeader).not.toHaveAttribute('draggable');
  });
});
