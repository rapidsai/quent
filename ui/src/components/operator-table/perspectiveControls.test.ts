// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { describe, expect, it } from 'vitest';
import {
  buildPerspectiveAggregates,
  buildPerspectiveColumnConfig,
  buildPerspectiveControls,
  buildPerspectiveRowFilter,
  buildPerspectiveSort,
  defaultPerspectiveGroupBy,
  parsePerspectiveSort,
  reorderPerspectiveColumns,
  resolvePerspectiveColumns,
  resolvePerspectiveGroupBy,
  togglePerspectiveControl,
} from './perspectiveControls';
import { normalizeOperatorTableGroups, normalizeOperatorTableStat } from './types';

describe('Perspective controls', () => {
  it('separates canonical group fields from numeric columns and excludes arbitrary string attributes', () => {
    const controls = buildPerspectiveControls({
      Worker: 'string',
      'Plan ID': 'string',
      'Operator ID': 'string',
      'Attribute: format': 'string',
      'device › name': 'string',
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
    expect(defaultPerspectiveGroupBy(controls.groupByOptions)).toEqual([
      'Plan',
      'Worker',
      'Physical Operator Type',
    ]);
    expect(resolvePerspectiveGroupBy(controls.groupByOptions, [])).toEqual([]);
    expect(
      resolvePerspectiveGroupBy(controls.groupByOptions, ['Worker', 'Missing', 'Plan'])
    ).toEqual(['Worker', 'Plan']);
    expect(controls.columnOptions).toEqual([
      { value: 'Duration (s)', label: 'Duration (s)' },
      {
        value: 'Statistic: rows',
        label: 'rows',
        title: 'Statistic: rows',
      },
    ]);
  });

  it('resolves persisted column selection and ordering against schema columns', () => {
    const options = [
      { value: 'Duration (s)', label: 'Duration (s)' },
      { value: 'rows', label: 'rows' },
      { value: 'bytes', label: 'bytes' },
    ];

    expect(resolvePerspectiveColumns(options, null, ['bytes', 'missing', 'rows'])).toEqual([
      'bytes',
      'rows',
      'Duration (s)',
    ]);
    expect(
      resolvePerspectiveColumns(options, new Set(['Duration (s)', 'bytes']), ['bytes', 'rows'])
    ).toEqual(['bytes', 'Duration (s)']);
    expect(resolvePerspectiveColumns(options, new Set(), ['bytes'])).toEqual([]);
  });

  it('disables Perspective coloring so Quent can apply its shared scale', () => {
    expect(buildPerspectiveColumnConfig(['Duration (s)', 'rows'])).toEqual({
      'Duration (s)': { fg_mode: 'disabled', bg_mode: 'disabled' },
      rows: { fg_mode: 'disabled', bg_mode: 'disabled' },
    });
  });

  it('maps shared aggregation and sorting state to Perspective config', () => {
    expect(buildPerspectiveAggregates(['rows', 'bytes'], 'mean')).toEqual({
      rows: 'avg',
      bytes: 'avg',
    });
    expect(buildPerspectiveAggregates(['rows'], 'stdev')).toEqual({ rows: 'stddev' });
    expect(
      buildPerspectiveSort([
        { id: 'rows', desc: true },
        { id: 'bytes', desc: false },
      ])
    ).toEqual([
      ['rows', 'desc'],
      ['bytes', 'asc'],
    ]);
    expect(
      parsePerspectiveSort([
        ['rows', 'desc'],
        ['bytes', 'asc'],
      ])
    ).toEqual([
      { id: 'rows', desc: true },
      { id: 'bytes', desc: false },
    ]);
  });

  it('filters source rows that have no visible values', () => {
    expect(buildPerspectiveRowFilter(['rows', 'bytes "sent"'], ['plan-1'])).toEqual({
      expressions: {
        __quent_has_visible_value: 'is_not_null("rows") or is_not_null("bytes \\"sent\\"")',
      },
      filter: [
        ['Plan ID', 'in', ['plan-1']],
        ['__quent_has_visible_value', '==', true],
      ],
    });
  });

  it('maps legacy deep-link groups to Perspective dimensions', () => {
    expect(normalizeOperatorTableGroups(['partition', 'parent_item_type', 'item_type'])).toEqual([
      'Plan',
      'Worker',
      'Logical Operator Type',
      'Physical Operator Type',
    ]);
    expect(normalizeOperatorTableStat('duration_s')).toBe('Duration (s)');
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
