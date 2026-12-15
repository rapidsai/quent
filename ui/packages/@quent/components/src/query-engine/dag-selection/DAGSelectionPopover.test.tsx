// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useState } from 'react';
import { flattenStatistics } from '@quent/utils';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vite-plus/test';
import { DAGSelectionPopover } from './DAGSelectionPopover';

vi.mock('./DAGSelectionControls', () => ({
  DAGSelectionControls: () => <div>Selection controls</div>,
}));

function ControlledSelectionPopover({ selectedNodeCount }: { selectedNodeCount: number }) {
  const [open, setOpen] = useState(false);
  return (
    <DAGSelectionPopover
      operators={[]}
      operatorStatFields={flattenStatistics([{ key: 'rows', value: 0 }])}
      selectedNodeCount={selectedNodeCount}
      open={open}
      onOpenChange={setOpen}
    />
  );
}

describe('DAGSelectionPopover', () => {
  it('opens from the search trigger and closes on an outside click', async () => {
    const user = userEvent.setup();
    render(
      <>
        <ControlledSelectionPopover selectedNodeCount={0} />
        <button type="button">Outside target</button>
      </>
    );

    const trigger = screen.getByRole('button', { name: 'Select nodes' });
    expect(screen.queryByText('Selection controls')).not.toBeInTheDocument();

    await user.click(trigger);
    expect(screen.getByText('Selection controls')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Outside target' }));
    expect(screen.queryByText('Selection controls')).not.toBeInTheDocument();
  });

  it('shows the selected node count on the trigger only when nodes are selected', () => {
    const { rerender } = render(<ControlledSelectionPopover selectedNodeCount={0} />);
    expect(screen.queryByTestId('selection-count')).not.toBeInTheDocument();

    rerender(<ControlledSelectionPopover selectedNodeCount={3} />);
    expect(screen.getByTestId('selection-count')).toHaveTextContent('3');
  });
});
