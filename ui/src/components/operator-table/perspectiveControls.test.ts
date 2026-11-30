// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { describe, expect, it } from 'vitest';
import {
  buildPerspectiveColumnConfig,
  buildPerspectiveControls,
  togglePerspectiveControl,
} from './perspectiveControls';

describe('Perspective controls', () => {
  it('separates group fields from numeric columns and hides internal ids', () => {
    const controls = buildPerspectiveControls({
      Worker: 'string',
      Plan: 'string',
      'Plan ID': 'string',
      'Operator ID': 'string',
      'Physical Operator Type': 'string',
      'Physical Operator Instance': 'string',
      'Duration (s)': 'float',
      'Statistic: rows': 'integer',
    });

    expect(controls.groupByOptions.map(option => option.value)).toEqual([
      'Worker',
      'Plan',
      'Physical Operator Type',
      'Physical Operator Instance',
    ]);
    expect(controls.groupBy).toEqual([
      'Worker',
      'Plan',
      'Physical Operator Type',
      'Physical Operator Instance',
    ]);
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
});
