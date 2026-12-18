// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Provider } from 'jotai';
import type { ComponentProps } from 'react';
import { describe, expect, it } from 'vite-plus/test';
import { rankOperatorStatistics } from '@/lib/queryStatistics';
import { QuerySummaryMetrics } from './QuerySummaryMetrics';

const bundle: ComponentProps<typeof QuerySummaryMetrics>['bundle'] = {
  duration_s: 9,
  quantity_specs: {},
  entities: {
    workers: {},
    query: {
      id: 'query',
      instance_name: null,
      start_unix_ns: null,
      custom_attributes: [],
      planning_s: 1,
      executing_s: 3,
      completed_s: 8,
    },
  },
};

function cardValue(label: string) {
  return screen.getByText(label).closest('dt')?.parentElement?.querySelector('dd:last-child');
}

describe('QuerySummaryMetrics', () => {
  it('shows timing and worker metrics by default', () => {
    render(<QuerySummaryMetrics bundle={bundle} operatorStatistics={[]} />, { wrapper: Provider });
    expect(cardValue('Trace duration')).toHaveTextContent('9.00s');
    expect(cardValue('Planning time')).toHaveTextContent('2.00s');
    expect(cardValue('Execution time')).toHaveTextContent('5.00s');
    expect(cardValue('Workers')).toHaveTextContent('0');
    expect(screen.queryByLabelText('Selected operator statistics')).not.toBeInTheDocument();
    expect(screen.queryByText('Operators')).not.toBeInTheDocument();
    expect(screen.queryByText('Resources')).not.toBeInTheDocument();
  });

  it('updates for the opened query and distinguishes missing timings from zero', () => {
    const { rerender } = render(<QuerySummaryMetrics bundle={bundle} operatorStatistics={[]} />, {
      wrapper: Provider,
    });

    rerender(
      <QuerySummaryMetrics
        operatorStatistics={[]}
        bundle={{
          ...bundle,
          duration_s: 4,
          entities: {
            ...bundle.entities,
            query: {
              ...bundle.entities.query,
              id: 'next-query',
              planning_s: null,
              executing_s: 0,
              completed_s: 0,
            },
          },
        }}
      />
    );

    expect(cardValue('Trace duration')).toHaveTextContent('4.00s');
    expect(cardValue('Planning time')).toHaveTextContent('Not recorded');
    expect(cardValue('Execution time')).toHaveTextContent('0.00ns');
  });

  it('adds statistics below the overview without a cap and changes aggregation per card', async () => {
    const { leaders } = rankOperatorStatistics(
      [2, 8].map((value, index) => ({
        id: `scan-${index}`,
        plan_id: null,
        parent_operator_ids: [],
        instance_name: 'Scan',
        operator_type_name: 'Scan',
        custom_attributes: [],
        active_span: null,
        statistics: {
          custom_statistics: ['alpha', 'beta', 'delta', 'epsilon', 'gamma', 'rows', 'zeta'].map(
            key => ({
              value: { key, value },
              quantity: null,
            })
          ),
        },
      }))
    );
    const user = userEvent.setup();
    render(<QuerySummaryMetrics bundle={bundle} operatorStatistics={leaders} />, {
      wrapper: Provider,
    });
    const picker = screen.getByRole('combobox', { name: 'Operator statistic cards' });
    await user.click(picker);
    const options = within(screen.getByRole('listbox'));
    for (const name of ['rows', 'beta', 'delta', 'gamma', 'epsilon', 'zeta', 'alpha']) {
      await user.click(options.getByRole('option', { name }));
    }
    await user.keyboard('{Escape}');

    const overview = screen.getByLabelText('Query overview');
    const custom = screen.getByLabelText('Selected operator statistics');
    expect(overview.nextElementSibling).toBe(custom);
    expect(within(overview).getByText('Workers')).toBeInTheDocument();
    expect(within(custom).getAllByRole('button', { name: /^Remove/ })).toHaveLength(7);
    expect(cardValue('rows')).toHaveTextContent('10');
    const aggregation = screen.getByRole('combobox', { name: 'Aggregation for rows' });
    expect(aggregation).toHaveTextContent('Sum');
    for (const [mode, value] of [
      ['Min', '2'],
      ['Max', '8'],
      ['Mean', '5'],
      ['Std dev', '4.24'],
    ]) {
      await user.click(aggregation);
      await user.click(screen.getByRole('option', { name: mode }));
      expect(cardValue('rows')).toHaveTextContent(value);
      expect(cardValue('alpha')).toHaveTextContent('10');
    }

    await user.click(within(custom).getByRole('button', { name: 'Remove beta card' }));
    expect(within(custom).queryByText('beta')).not.toBeInTheDocument();
    expect(cardValue('alpha')).toHaveTextContent('10');
    await user.click(picker);
    expect(screen.getByRole('option', { name: 'beta' })).toHaveAttribute('aria-selected', 'false');
    await user.click(screen.getByRole('button', { name: 'All' }));
    expect(screen.getByRole('option', { name: 'beta' })).toHaveAttribute('aria-selected', 'true');
    await user.keyboard('{Escape}');
    expect(within(custom).getAllByRole('button', { name: /^Remove/ })).toHaveLength(7);
    expect(cardValue('beta')).toHaveTextContent('10');
    expect(cardValue('rows')).toHaveTextContent('4.24');
  });
});
