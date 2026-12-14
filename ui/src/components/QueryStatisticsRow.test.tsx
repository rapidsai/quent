// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ComponentProps } from 'react';
import { describe, expect, it } from 'vite-plus/test';
import { QueryStatisticsRow } from './QueryStatisticsRow';

const bundle: ComponentProps<typeof QueryStatisticsRow>['bundle'] = {
  duration_s: 9,
  entities: {
    query: {
      id: 'query',
      instance_name: null,
      start_unix_ns: null,
      custom_attributes: [],
      planning_s: 1,
      executing_s: 3,
      completed_s: 8,
    },
    workers: {},
    operators: {
      scan: {
        id: 'scan',
        plan_id: 'plan',
        parent_operator_ids: [],
        instance_name: 'Scan',
        operator_type_name: 'Scan',
        custom_attributes: [],
        active_span: null,
        statistics: null,
      },
    },
    resources: {},
  },
};

function cardValue(label: string) {
  return screen.getByText(label).nextElementSibling;
}

describe('QueryStatisticsRow', () => {
  it('opens from the collapsed trace preview and closes again', async () => {
    const user = userEvent.setup();
    render(<QueryStatisticsRow bundle={bundle} />);
    const trigger = screen.getByText('Query statistics').closest('summary')!;
    const disclosure = trigger.closest('details');

    expect(disclosure).not.toHaveAttribute('open');
    expect(screen.getByText('9.00s trace')).toBeInTheDocument();

    await user.click(trigger);
    expect(disclosure).toHaveAttribute('open');
    expect(cardValue('Trace duration')).toHaveTextContent('9.00s');
    expect(cardValue('Planning time')).toHaveTextContent('2.00s');
    expect(cardValue('Execution time')).toHaveTextContent('5.00s');
    expect(cardValue('Workers')).toHaveTextContent('0');
    expect(cardValue('Operators')).toHaveTextContent('1');
    expect(cardValue('Resources')).toHaveTextContent('0');

    await user.click(trigger);
    expect(disclosure).not.toHaveAttribute('open');
  });

  it('updates for the opened query and distinguishes missing timings from zero', async () => {
    const user = userEvent.setup();
    const { rerender } = render(<QueryStatisticsRow bundle={bundle} />);
    await user.click(screen.getByText('Query statistics'));

    rerender(
      <QueryStatisticsRow
        bundle={{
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
            operators: {},
          },
        }}
      />
    );

    expect(screen.getByText('Query statistics').closest('details')).toHaveAttribute('open');
    expect(cardValue('Trace duration')).toHaveTextContent('4.00s');
    expect(cardValue('Planning time')).toHaveTextContent('Not recorded');
    expect(cardValue('Execution time')).toHaveTextContent('0.00ns');
    expect(cardValue('Operators')).toHaveTextContent('0');
  });
});
