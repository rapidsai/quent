// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { render, screen } from '@testing-library/react';
import { Provider, createStore } from 'jotai';
import { describe, expect, it, vi } from 'vitest';
import { PivotedStatTable, formatStatValue, type PivotedStatTableSchema } from '@quent/components';
import {
  buildStatisticFieldPresentations,
  type Operator,
  type QueryEntities,
  type QuantitySpec,
} from '@quent/utils';
import {
  areOperatorRowsAggregating,
  buildOperatorGroupRows,
  buildOperatorNumericFormats,
  buildOperatorRows,
} from './utils';
import type { OperatorTableRow } from './types';

function makeEntities(statistics: NonNullable<Operator['statistics']>): QueryEntities {
  return {
    engine: {
      id: 'engine',
      start_time_unix_ns: null,
      duration_s: null,
      instance_name: null,
      implementation: null,
      custom_attributes: [],
    },
    query: {
      id: 'query',
      instance_name: null,
      custom_attributes: [],
      start_unix_ns: null,
      planning_s: null,
      executing_s: null,
      completed_s: null,
    },
    plans: {
      plan: { id: 'plan', instance_name: null, parent: null, worker_id: null, edges: [] },
    },
    operators: {
      scan: {
        id: 'scan',
        plan_id: 'plan',
        parent_operator_ids: [],
        instance_name: 'Scan',
        operator_type_name: 'Scan',
        custom_attributes: [],
        active_span: { start: 1, end: 3 },
        statistics,
      },
    },
    workers: {},
    ports: {},
    resources: {},
    resource_groups: {},
    resource_types: {},
    resource_group_types: {},
    fsm_types: {},
  };
}

const schema: PivotedStatTableSchema<OperatorTableRow> = {
  groups: { item: { id: row => row.itemId, label: row => row.itemName } },
  itemId: row => row.itemId,
  scopeId: row => row.scopeId,
  itemType: row => row.itemType,
  stats: row => row.stats,
};

const quantitySpecs: Record<string, QuantitySpec> = {
  bytes: {
    symbol: 'B',
    singular: 'byte',
    plural: 'bytes',
    occupancy_prefix: 'Iec',
    rate_prefix: 'Si',
  },
  seconds: {
    symbol: 's',
    singular: 'second',
    plural: 'seconds',
    occupancy_prefix: 'None',
    rate_prefix: 'None',
  },
};

function renderRows(rows: OperatorTableRow[], isAggregating = false, activeIndices = ['item']) {
  const statMetadata = buildStatisticFieldPresentations(rows.flatMap(row => row.stats));
  render(
    <Provider store={createStore()}>
      <PivotedStatTable
        rows={rows}
        schema={schema}
        activeIndices={activeIndices}
        isAggregating={isAggregating}
        renderConfig={{
          getStatLabel: stat => statMetadata.get(stat)?.label ?? stat,
          getStatTitle: stat => statMetadata.get(stat)?.title ?? stat,
          formatValue: (value, statName, quantity) =>
            formatStatValue(
              value,
              statMetadata.get(statName)?.fieldName ?? statName,
              quantitySpecs,
              quantity
            ),
        }}
        interaction={{
          hoveredStat: null,
          setHoveredStat: vi.fn(),
          hoveredItemId: null,
          selectedItemIds: new Set(),
        }}
      />
    </Provider>
  );
}

const structuredStatistics = {
  custom_statistics: [
    {
      value: {
        key: 'Execution profile',
        value: [
          {
            key: 'Data volume',
            value: [{ key: 'Input', value: [{ key: 'batches', value: 5 }] }],
          },
        ],
      },
      quantity: null,
    },
    {
      value: {
        key: 'device',
        value: [
          { key: 'name', value: 'GPU' },
          { key: 'count', value: 0 },
          { key: 'count', value: 3 },
          { key: 'details', value: [{ key: 'bytes', value: 2048n }] },
        ],
      },
      quantity: null,
    },
    {
      value: {
        key: 'devices',
        value: [[{ key: 'name', value: 'GPU' }], [{ key: 'name', value: ['CPU', 'Disk'] }]],
      },
      quantity: null,
    },
    { value: { key: 'rows', value: 0 }, quantity: null },
    { value: { key: 'rows', value: 7 }, quantity: null },
    { value: { key: 'batches', value: 6 }, quantity: null },
    { value: { key: 'input_bytes', value: 1024 }, quantity: 'bytes' },
  ],
} satisfies NonNullable<Operator['statistics']>;

describe('operator table structured statistics', () => {
  it('renders scalar leaves instead of parent structs through the real pivot table', () => {
    const rows = buildOperatorRows(makeEntities(structuredStatistics), new Set(['plan']));
    renderRows(rows);

    expect(
      screen.getByRole('columnheader', {
        name: 'Execution profile › Data volume › Input › batches',
      })
    ).toBeInTheDocument();
    expect(
      screen.getByTitle('Execution profile › Data volume › Input › batches')
    ).toHaveTextContent('Execution profile › Data volume › Input › batches');
    expect(screen.getByRole('columnheader', { name: 'batches' })).toBeInTheDocument();
    expect(
      screen.queryByRole('columnheader', { name: 'Execution profile' })
    ).not.toBeInTheDocument();
    expect(screen.getByRole('columnheader', { name: 'device › name' })).toBeInTheDocument();
    expect(screen.getByRole('columnheader', { name: 'device › count' })).toBeInTheDocument();
    expect(screen.getByRole('columnheader', { name: 'device › count [2]' })).toBeInTheDocument();
    expect(
      screen.getByRole('columnheader', { name: 'device › details › bytes' })
    ).toBeInTheDocument();
    expect(screen.getByTitle('device › details › bytes')).toHaveTextContent(
      'device › details › bytes'
    );
    expect(screen.queryByRole('columnheader', { name: 'device' })).not.toBeInTheDocument();
    expect(screen.queryByRole('columnheader', { name: 'devices' })).not.toBeInTheDocument();
    expect(screen.getByRole('cell', { name: 'GPU' })).toBeInTheDocument();
    expect(screen.getByRole('cell', { name: '2.00 KiB' })).toBeInTheDocument();
    expect(rows[0].stats).toContainEqual(
      expect.objectContaining({ key: 'input_bytes', value: 1024, quantity: 'bytes' })
    );
  });

  it('aggregates each scalar leaf independently', () => {
    const rows = buildOperatorRows(makeEntities(structuredStatistics), new Set(['plan']));
    renderRows(rows, true);

    expect(screen.getByRole('cell', { name: '1.00 KiB' })).toBeInTheDocument();
    expect(screen.getByRole('cell', { name: '7.00' })).toBeInTheDocument();
    expect(screen.getByRole('columnheader', { name: 'rows' })).toBeInTheDocument();
    expect(screen.getByRole('columnheader', { name: 'rows [2]' })).toBeInTheDocument();
  });

  it('retains repeated scalar leaves with their own quantities and omits lists', () => {
    const rows = buildOperatorRows(
      makeEntities({
        custom_statistics: [
          { value: { key: 'work', value: 1024n }, quantity: 'bytes' },
          { value: { key: 'work', value: 2 }, quantity: 'seconds' },
          { value: { key: 'sizes', value: [1024n, 2048n] }, quantity: 'bytes' },
        ],
      }),
      new Set(['plan'])
    );
    renderRows(rows);

    expect(rows[0].stats.slice(1)).toMatchObject([
      { key: 'work', value: 1024n, quantity: 'bytes' },
      { key: 'work [2]', value: 2, quantity: 'seconds' },
    ]);
    expect(rows[0].stats.some(stat => stat.key === 'sizes')).toBe(false);
    expect(screen.getByRole('cell', { name: '1.00 KiB' })).toBeInTheDocument();
    expect(screen.getByRole('cell', { name: '2.00 s' })).toBeInTheDocument();
  });

  it.each([
    ['bytes', 'bytes', '2.00 KiB'],
    ['bytes', 'seconds', '-'],
  ])('aggregates quantities %s and %s as %s', (first, second, expected) => {
    const entities = makeEntities({
      custom_statistics: [{ value: { key: 'work', value: 1024 }, quantity: first }],
    });
    entities.operators.other = {
      ...entities.operators.scan,
      id: 'other',
      statistics: {
        custom_statistics: [{ value: { key: 'work', value: 1024 }, quantity: second }],
      },
    };
    renderRows(buildOperatorRows(entities, new Set(['plan'])), true, []);
    expect(screen.getByRole('cell', { name: expected })).toBeInTheDocument();
  });

  it('extracts lightweight group keys and consistent numeric formats without materializing full rows', () => {
    const entities = makeEntities({
      custom_statistics: [
        { value: { key: 'input_bytes', value: 1024 }, quantity: 'bytes' },
        { value: { key: 'mixed', value: 1 }, quantity: 'bytes' },
      ],
    });
    entities.plans.plan.worker_id = 'missing-worker';
    entities.operators.other = {
      ...entities.operators.scan,
      id: 'other',
      instance_name: 'Scan 2',
      statistics: {
        custom_statistics: [
          { value: { key: 'input_bytes', value: 2048 }, quantity: 'bytes' },
          { value: { key: 'mixed', value: 2 }, quantity: 'seconds' },
        ],
      },
    };

    const groupRows = buildOperatorGroupRows(entities, new Set(['plan']));
    expect(groupRows).toHaveLength(2);
    expect(groupRows[0]).toMatchObject({
      worker: 'missing-worker',
      plan: 'plan',
      physicalOperatorType: 'Scan',
      physicalOperatorInstance: 'Scan',
    });
    expect(
      areOperatorRowsAggregating(groupRows, ['Plan', 'Worker', 'Physical Operator Type'])
    ).toBe(true);
    expect(areOperatorRowsAggregating(groupRows, ['Physical Operator Instance'])).toBe(false);

    const formats = buildOperatorNumericFormats(entities, new Set(['plan']));
    expect(formats.get('input_bytes')).toEqual({ fieldName: 'input_bytes', quantity: 'bytes' });
    expect(formats.get('mixed')).toEqual({ fieldName: 'mixed' });
  });
});
