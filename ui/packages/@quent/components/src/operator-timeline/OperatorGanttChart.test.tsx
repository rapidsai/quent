// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { act, fireEvent, render, renderHook, screen } from '@testing-library/react';
import type { ReactNode } from 'react';
import { Provider, createStore } from 'jotai';
import { describe, expect, it, vi } from 'vite-plus/test';
import {
  useOperatorSelection,
  useOperatorSelectionActions,
  useSelectedOperatorIds,
  useSelectedOperatorsData,
  useSetZoomRange,
} from '@quent/hooks';
import type { EntityRef, Operator, QueryBundle } from '@quent/utils';
import { DAGNodeInfoPanel } from '../dag/DAGNodeInfoPanel';
import { QueryToolbar } from '../timeline/QueryToolbar';
import { OperatorGanttChart } from './OperatorGanttChart';
import type { OperatorActiveSpanEntry } from './types';
import { operatorsWithActiveSpans, operatorsWithActiveSpansForWorker } from './utils';

const mocks = vi.hoisted(() => ({
  ganttChart: vi.fn(),
}));

vi.mock('../timeline/timelineEchartsTheme', () => ({
  useTimelineEchartsTheme: () => ({ textColor: '#000000' }),
}));

vi.mock('../gantt-chart/GanttChart', () => ({
  GanttChart: (props: { onEvents: { click: (params: unknown) => void } }) => {
    mocks.ganttChart(props);
    return null;
  },
}));

function makeOperator(id: string, parentOperatorIds: string[] = []): Operator {
  return {
    id,
    plan_id: 'plan',
    parent_operator_ids: parentOperatorIds,
    instance_name: id,
    operator_type_name: 'test',
    custom_attributes: [],
    statistics: null,
    active_span: null,
  };
}

function SelectionControls() {
  const selection = useOperatorSelection();
  const selectedIds = useSelectedOperatorIds();
  const selectedOperatorsData = useSelectedOperatorsData();
  const updateSelection = useOperatorSelectionActions();

  return (
    <>
      <button
        type="button"
        onClick={() =>
          updateSelection({
            type: 'add',
            selectionId: 'parent',
            label: 'parent',
            operatorIds: ['parent', 'left', 'right'],
            selectedData: {
              nodeId: 'parent',
              label: 'parent',
              operationType: 'test',
              statistics: [],
              relatedOperators: [
                {
                  nodeId: 'left',
                  label: 'left',
                  operationType: 'test',
                  statistics: [],
                },
                {
                  nodeId: 'right',
                  label: 'right',
                  operationType: 'test',
                  statistics: [],
                },
              ],
            },
          })
        }
      >
        Select parent
      </button>
      <output data-testid="selection-ids">{JSON.stringify([...selectedIds].sort())}</output>
      <output data-testid="selection-groups">
        {JSON.stringify([...selection.selections.keys()].sort())}
      </output>
      <output data-testid="selected-operators">
        {JSON.stringify(selectedOperatorsData.map(operator => operator.nodeId).sort())}
      </output>
    </>
  );
}

describe('OperatorGanttChart', () => {
  it('formats the hovered timestamp using the visible window', () => {
    const operator = makeOperator('scan');
    const operators: OperatorActiveSpanEntry[] = [
      {
        operatorId: operator.id,
        label: operator.id,
        typeName: 'test',
        startMs: 1000,
        endMs: 2000,
        rowIndex: 0,
        planId: 'plan',
        statistics: [],
      },
    ];

    const store = createStore();
    const wrapper = ({ children }: { children: ReactNode }) => (
      <Provider store={store}>{children}</Provider>
    );
    const { result: setZoomRange } = renderHook(useSetZoomRange, { wrapper });
    act(() => setZoomRange.current({ start: 1.2, end: 1.3 }));
    render(
      <OperatorGanttChart
        operators={operators}
        allOperators={[operator]}
        durationSeconds={2}
        isDark={false}
      />,
      { wrapper }
    );
    render(
      mocks.ganttChart.mock.lastCall?.[0].renderTooltip({
        timestampMs: 1250,
        clientX: 10,
        clientY: 10,
      }),
      { wrapper }
    );

    expect(screen.getByText('scan')).toBeVisible();
    expect(screen.getByText('1.2500s')).toBeVisible();
    act(() => setZoomRange.current({ start: 0, end: 2 }));
    expect(screen.getByText('1.250s')).toBeVisible();
  });

  it.each(['plan', 'worker'])(
    'filters and opens details when an operator is selected from the %s timeline',
    scope => {
      const operator: Operator = {
        ...makeOperator('scan'),
        active_span: { start: 0, end: 1 },
        custom_attributes: [
          { key: 'source', value: 'First input' },
          { key: 'Configuration', value: [{ key: 'expression', value: 'price * discount' }] },
          { key: 'source', value: 'Second input' },
        ],
        statistics: { custom_statistics: [{ value: { key: 'rows', value: 0 }, quantity: null }] },
      };
      const bundle = {
        entities: { operators: { scan: operator } },
        plan_tree: { id: 'plan', worker: 'worker', children: [] },
      } as unknown as QueryBundle<EntityRef>;
      const operators =
        scope === 'plan'
          ? operatorsWithActiveSpans(bundle, 'plan')
          : operatorsWithActiveSpansForWorker(bundle, 'worker');

      render(
        <Provider store={createStore()}>
          <SelectionControls />
          <DAGNodeInfoPanel />
          <OperatorGanttChart
            operators={operators}
            allOperators={[operator]}
            durationSeconds={1}
            isDark={false}
          />
        </Provider>
      );
      act(() => {
        mocks.ganttChart.mock.lastCall?.[0].onEvents.click({
          dataIndex: 0,
          seriesName: 'operator-span',
        });
      });

      expect(screen.getByTestId('selection-ids')).toHaveTextContent(JSON.stringify(['scan']));
      expect(screen.getByRole('heading', { name: 'Attributes' })).toBeVisible();
      expect(screen.getByRole('button', { name: 'Toggle details' })).toBeEnabled();
    }
  );

  it('adds the DAG group from a bar without replacing other selections', () => {
    const parent = makeOperator('parent');
    const child = makeOperator('child', ['parent']);
    const other = makeOperator('other');
    const operators: OperatorActiveSpanEntry[] = [parent, other].map((operator, index) => ({
      operatorId: operator.id,
      label: operator.id,
      typeName: 'test',
      startMs: 0,
      endMs: 1,
      rowIndex: index,
      planId: 'plan',
      statistics: [],
    }));
    render(
      <Provider store={createStore()}>
        <SelectionControls />
        <DAGNodeInfoPanel />
        <OperatorGanttChart
          operators={operators}
          allOperators={[parent, child, other]}
          durationSeconds={1}
          isDark={false}
        />
      </Provider>
    );
    const clickBar = (dataIndex: number) =>
      act(() => {
        mocks.ganttChart.mock.lastCall?.[0].onEvents.click({
          dataIndex,
          seriesName: 'operator-span',
        });
      });

    clickBar(1);
    clickBar(0);
    expect(screen.getByTestId('selection-ids')).toHaveTextContent(
      JSON.stringify(['child', 'other', 'parent'])
    );
    expect(screen.getByTestId('selection-groups')).toHaveTextContent(
      JSON.stringify(['other', 'parent'])
    );
    expect(
      screen.getByRole('group', { name: 'Operator Gantt chart: parent, other' })
    ).toHaveAttribute('data-selected-operator-ids', 'other parent');
    expect(screen.getByTestId('operator-accordion-parent')).toBeVisible();
    expect(screen.getByTestId('operator-accordion-other')).toBeVisible();

    clickBar(0);
    expect(screen.getByTestId('selection-ids')).toHaveTextContent(JSON.stringify(['other']));
    expect(screen.getByTestId('selection-groups')).toHaveTextContent(JSON.stringify(['other']));
    expect(screen.queryByTestId('operator-accordion-parent')).not.toBeInTheDocument();
    expect(screen.getByTestId('operator-accordion-other')).toBeVisible();
  });

  it('splits a selected parent when a covered child is deselected', () => {
    const allOperators = [
      makeOperator('parent'),
      makeOperator('left', ['parent']),
      makeOperator('right', ['parent']),
    ];
    const operators: OperatorActiveSpanEntry[] = [
      {
        operatorId: 'left',
        label: 'left',
        typeName: 'test',
        startMs: 0,
        endMs: 1,
        rowIndex: 0,
        planId: 'plan',
        statistics: [],
      },
    ];

    render(
      <Provider>
        <SelectionControls />
        <QueryToolbar />
        <DAGNodeInfoPanel />
        <OperatorGanttChart
          operators={operators}
          allOperators={allOperators}
          durationSeconds={1}
          isDark={false}
        />
      </Provider>
    );

    fireEvent.click(screen.getByRole('button', { name: 'Select parent' }));
    const scrollIntoView = vi.mocked(Element.prototype.scrollIntoView);
    scrollIntoView.mockClear();
    act(() => {
      mocks.ganttChart.mock.lastCall?.[0].onEvents.click({
        dataIndex: 0,
        seriesName: 'operator-span',
      });
    });

    expect(screen.getByTestId('selection-ids')).toHaveTextContent(JSON.stringify(['right']));
    expect(screen.getByTestId('selection-groups')).toHaveTextContent(JSON.stringify(['right']));
    expect(screen.getByTestId('selected-operators')).toHaveTextContent(JSON.stringify(['right']));
    expect(screen.queryByRole('button', { name: 'Remove parent' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Remove right' })).toBeInTheDocument();
    expect(screen.getByTestId('operator-accordion-right')).toBeVisible();
    expect(screen.queryByTestId('operator-accordion-parent')).not.toBeInTheDocument();
    expect(scrollIntoView).not.toHaveBeenCalled();
  });
});
