// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Provider as JotaiProvider, createStore } from 'jotai';
import { describe, expect, it, vi } from 'vite-plus/test';
import { expandedIdsAtom } from '@/atoms/resourceTree';
import { ResourceViewsMenu, type ResourceViewOption } from './ResourceViewsMenu';

const OPTIONS: readonly ResourceViewOption[] = [
  { id: '__operator_timeline__worker-1', label: 'Operators' },
  { id: '__long_entities__res-1', label: 'Entities' },
];

describe('ResourceViewsMenu', () => {
  it('renders nothing when there are no options', () => {
    const { container } = render(<ResourceViewsMenu options={[]} onActiveChange={vi.fn()} />);

    expect(container).toBeEmptyDOMElement();
  });

  it('lists all view options with their active states and stops row clicks', async () => {
    const user = userEvent.setup();
    const onRowClick = vi.fn();
    const onActiveChange = vi.fn();
    const store = createStore();
    store.set(expandedIdsAtom, new Set(['__long_entities__res-1']));
    render(
      <JotaiProvider store={store}>
        <div onClick={onRowClick}>
          <ResourceViewsMenu options={OPTIONS} onActiveChange={onActiveChange} />
        </div>
      </JotaiProvider>
    );

    const trigger = screen.getByRole('button', { name: 'Timeline views' });
    expect(trigger).toHaveAttribute('data-timeline-views', 'Operators Entities');
    await user.click(trigger);

    const operators = screen.getByRole('menuitemcheckbox', { name: 'Operators' });
    const entities = screen.getByRole('menuitemcheckbox', { name: 'Entities' });
    expect(operators).not.toBeChecked();
    expect(entities).toBeChecked();

    await user.click(operators);
    expect(onActiveChange).toHaveBeenCalledWith('__operator_timeline__worker-1', true);
    expect(onRowClick).not.toHaveBeenCalled();
    await waitFor(() => expect(operators).not.toBeInTheDocument());
    expect(trigger).not.toHaveFocus();
  });

  it('blurs the trigger when dismissed via outside pointer down', async () => {
    const user = userEvent.setup();
    render(<ResourceViewsMenu options={OPTIONS} onActiveChange={vi.fn()} />);

    const trigger = screen.getByRole('button', { name: 'Timeline views' });
    await user.click(trigger);
    expect(screen.getByRole('menuitemcheckbox', { name: 'Operators' })).toBeInTheDocument();

    fireEvent.pointerDown(document.body);
    await waitFor(() =>
      expect(screen.queryByRole('menuitemcheckbox', { name: 'Operators' })).not.toBeInTheDocument()
    );
    expect(trigger).not.toHaveFocus();
  });

  it('keeps focus on the trigger when toggling an option with the keyboard', async () => {
    const user = userEvent.setup();
    const onActiveChange = vi.fn();
    render(<ResourceViewsMenu options={OPTIONS} onActiveChange={onActiveChange} />);

    const trigger = screen.getByRole('button', { name: 'Timeline views' });
    trigger.focus();
    await user.keyboard('{Enter}');

    const operators = await screen.findByRole('menuitemcheckbox', { name: 'Operators' });
    expect(operators).toBeInTheDocument();

    await user.keyboard('{Enter}');
    expect(onActiveChange).toHaveBeenCalledWith('__operator_timeline__worker-1', true);
    await waitFor(() => expect(operators).not.toBeInTheDocument());
    expect(trigger).toHaveFocus();
  });

  it('keeps focus on the trigger when closed with Escape', async () => {
    const user = userEvent.setup();
    const onActiveChange = vi.fn();
    render(<ResourceViewsMenu options={OPTIONS} onActiveChange={onActiveChange} />);

    const trigger = screen.getByRole('button', { name: 'Timeline views' });
    trigger.focus();
    await user.keyboard('{Enter}');
    await screen.findByRole('menuitemcheckbox', { name: 'Operators' });

    await user.keyboard('{Escape}');
    await waitFor(() =>
      expect(screen.queryByRole('menuitemcheckbox', { name: 'Operators' })).not.toBeInTheDocument()
    );
    expect(onActiveChange).not.toHaveBeenCalled();
    expect(trigger).toHaveFocus();
  });
});
