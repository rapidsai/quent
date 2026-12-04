// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { SelectedItemList } from './selected-item-list';

const items = ['A', 'B', 'C'].map(value => ({ value }));

describe('SelectedItemList', () => {
  it('renders every selected item and removes one from its row', async () => {
    const user = userEvent.setup();
    const onRemoveItem = vi.fn();
    render(
      <SelectedItemList
        items={items}
        getItemId={item => item.value}
        getItemLabel={item => item.value}
        onRemoveItem={onRemoveItem}
      />
    );

    expect(screen.getAllByRole('listitem')).toHaveLength(3);
    await user.click(screen.getByRole('button', { name: 'Remove B' }));
    expect(onRemoveItem).toHaveBeenCalledWith('B');
  });

  it('reorders rows using their vertical midpoint', () => {
    const onReorderItems = vi.fn();
    render(
      <SelectedItemList
        items={items}
        getItemId={item => item.value}
        getItemLabel={item => item.value}
        onRemoveItem={vi.fn()}
        onReorderItems={onReorderItems}
      />
    );

    const source = screen.getByText('A').closest('[role="listitem"]')!;
    const target = screen.getByText('B').closest('[role="listitem"]')!;
    vi.spyOn(target, 'getBoundingClientRect').mockReturnValue({
      top: 0,
      height: 100,
    } as DOMRect);
    const dataTransfer = {
      effectAllowed: 'none',
      dropEffect: 'none',
      setData: vi.fn(),
    } as unknown as DataTransfer;

    fireEvent.dragStart(source, { dataTransfer });
    fireEvent.dragOver(target, { clientY: 75, dataTransfer });
    fireEvent.drop(target, { clientY: 75, dataTransfer });

    expect(onReorderItems).toHaveBeenCalledWith(['B', 'A', 'C']);
  });
});
