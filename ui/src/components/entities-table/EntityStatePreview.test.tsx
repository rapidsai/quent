// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { render, screen } from '@testing-library/react';
import type { FiniteStateMachine } from '@quent/utils';
import { describe, expect, it } from 'vite-plus/test';
import { EntityStatePreview } from './EntityStatePreview';

function transitions(
  ...states: [name: string, timestamp: number][]
): FiniteStateMachine['transitions'] {
  return states.map(([name, timestamp]) => ({
    name,
    timestamp,
    usages: [],
    attributes: [],
    derived_attributes: [],
  }));
}

describe('EntityStatePreview', () => {
  it('groups repeated states and does not assign time to the terminal state', () => {
    render(
      <EntityStatePreview
        transitions={transitions(['Work', 1], ['Wait', 2], ['Work', 3], ['Done', 5])}
        usageDuration={3}
        maxUsageDuration={6}
      />
    );

    expect(screen.getByRole('img', { name: 'Work: 3.00s (75%)' })).toBeInTheDocument();
    const wait = screen.getByRole('img', { name: 'Wait: 1.00s (25%)' });
    expect(wait).toBeInTheDocument();
    expect(wait.parentElement).toHaveStyle({ width: '50%' });
    expect(screen.queryByRole('img', { name: /Done/ })).not.toBeInTheDocument();
  });

  it('omits the breakdown when there is no measured state duration', () => {
    render(
      <EntityStatePreview
        transitions={transitions(['Ready', 0], ['Done', 0])}
        usageDuration={0}
        maxUsageDuration={0}
      />
    );
    expect(screen.queryByRole('group', { name: 'FSM state breakdown' })).not.toBeInTheDocument();
  });
});
