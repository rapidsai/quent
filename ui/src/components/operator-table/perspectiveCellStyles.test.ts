// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { fireEvent } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { gradientBg } from '@quent/components';
import { computeScaleRange, SCALE_TYPE } from '@quent/utils';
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
      [
        { __ROW_PATH__: [], rows: 1_000 },
        { __ROW_PATH__: ['worker-0'], rows: 800 },
        { __ROW_PATH__: ['worker-0', 'scan'], rows: 10 },
        { __ROW_PATH__: ['worker-0', 'join'], rows: 20 },
      ],
      ['rows'],
      2
    );

    expect(ranges.get('rows')).toEqual(computeScaleRange([10, 20]));
  });

  it('uses the aggregate row when there is no grouping', () => {
    const ranges = computePerspectiveLeafRanges([{ rows: 42 }], ['rows'], 0);

    expect(ranges.get('rows')).toEqual(computeScaleRange([42]));
  });

  it('maps row headers to their group-by field', () => {
    const groupBy = ['Worker', 'Plan', 'Physical Operator Type'];

    expect(
      getPerspectiveCellColumn({ type: 'row_header', value: 'Scan', row_header_x: 3 }, groupBy)
    ).toBe('Physical Operator Type');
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

  it('reorders draggable data headers with a before/after indicator', () => {
    const table = document.createElement('table');
    const headerRow = table.createTHead().insertRow();
    const rowsHeader = document.createElement('th');
    const bytesHeader = document.createElement('th');
    headerRow.append(rowsHeader, bytesHeader);
    document.body.append(table);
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
    const onSort = vi.fn();
    bytesHeader.addEventListener('click', onSort);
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
      })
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

    expect(rowsHeader).toHaveAttribute('draggable', 'true');
    fireEvent.dragStart(rowsHeader, { dataTransfer });
    fireEvent.dragOver(bytesHeader, { clientX: 75, dataTransfer });
    expect(bytesHeader.style.boxShadow).toContain('inset -3px 0 0');
    fireEvent.drop(bytesHeader, { clientX: 75, dataTransfer });

    expect(onReorderColumn).toHaveBeenCalledWith('rows', 'bytes', 'after');
    expect(bytesHeader.style.boxShadow).toBe('');
    fireEvent.click(bytesHeader);
    expect(onSort).not.toHaveBeenCalled();

    fireEvent.pointerDown(bytesHeader);
    fireEvent.click(bytesHeader);
    expect(onSort).toHaveBeenCalledOnce();

    handle?.dispose();
    table.remove();
    expect(unsubscribe).toHaveBeenCalledOnce();
    expect(rowsHeader).not.toHaveAttribute('draggable');
  });
});
