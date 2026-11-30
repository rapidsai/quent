// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { describe, expect, it } from 'vitest';
import {
  buildPerspectiveColumnConfig,
  buildPerspectiveControls,
  reorderPerspectiveColumns,
  togglePerspectiveControl,
} from './perspectiveControls';

describe('Perspective controls', () => {
  it('separates group fields from numeric columns and hides internal ids', () => {
    const controls = buildPerspectiveControls({
      Worker: 'string',
      'Plan ID': 'string',
      'Operator ID': 'string',
      'Physical Operator Instance': 'string',
      'Logical Operator Instance': 'string',
      Plan: 'string',
      'Physical Operator Type': 'string',
      'Logical Operator Type': 'string',
      'Duration (s)': 'float',
      'Statistic: rows': 'integer',
    });

    expect(controls.groupByOptions.map(option => option.value)).toEqual([
      'Plan',
      'Worker',
      'Logical Operator Type',
      'Logical Operator Instance',
      'Physical Operator Type',
      'Physical Operator Instance',
    ]);
    expect(controls.groupBy).toEqual(['Plan', 'Worker', 'Physical Operator Type']);
    expect(controls.columnOptions).toEqual([
      { value: 'Duration (s)', label: 'Duration (s)' },
      {
        value: 'Statistic: rows',
        label: 'rows',
        title: 'Statistic: rows',
      },
    ]);
    expect(controls.columns).toEqual(['Duration (s)', 'Statistic: rows']);
  });

  it('disables Perspective coloring so Quent can apply its shared scale', () => {
    expect(buildPerspectiveColumnConfig(['Duration (s)', 'rows'])).toEqual({
      'Duration (s)': { fg_mode: 'disabled', bg_mode: 'disabled' },
      rows: { fg_mode: 'disabled', bg_mode: 'disabled' },
    });
  });

  it('preserves custom order when values are toggled', () => {
    expect(togglePerspectiveControl(['Worker', 'Operator'], 'Plan')).toEqual([
      'Worker',
      'Operator',
      'Plan',
    ]);
    expect(togglePerspectiveControl(['Worker', 'Plan'], 'Worker')).toEqual(['Plan']);
  });

  it('reorders columns before or after the drop target', () => {
    const columns = ['rows', 'bytes', 'tasks'];

    expect(reorderPerspectiveColumns(columns, 'rows', 'bytes', 'after')).toEqual([
      'bytes',
      'rows',
      'tasks',
    ]);
    expect(reorderPerspectiveColumns(columns, 'tasks', 'bytes', 'before')).toEqual([
      'rows',
      'tasks',
      'bytes',
    ]);
  });
});
