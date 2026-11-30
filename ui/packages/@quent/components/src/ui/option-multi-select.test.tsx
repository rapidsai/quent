// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { OptionMultiSelect } from './option-multi-select';

describe('OptionMultiSelect', () => {
  it('shows a short label while exposing the full path as a title', async () => {
    const user = userEvent.setup();
    render(
      <OptionMultiSelect
        ariaLabel="Columns"
        triggerText="Choose columns"
        options={[
          {
            value: 'input-rows',
            label: 'rows',
            title: 'Execution profile › Data volume › Input › rows',
          },
        ]}
        selectedOptionIds={new Set()}
        onToggleOption={vi.fn()}
        onSelectAllOptions={vi.fn()}
        onSelectNoOptions={vi.fn()}
      />
    );

    await user.click(screen.getByRole('combobox', { name: 'Columns' }));

    expect(screen.getByText('rows')).toHaveAttribute(
      'title',
      'Execution profile › Data volume › Input › rows'
    );
  });

  it('reorders selected badges with drag and drop', () => {
    const onReorderOptions = vi.fn();
    render(
      <OptionMultiSelect
        ariaLabel="Columns"
        triggerText="Choose columns"
        options={[{ value: 'A' }, { value: 'B' }, { value: 'C' }]}
        selectedOptionIds={new Set(['C', 'A', 'B'])}
        onToggleOption={vi.fn()}
        onSelectAllOptions={vi.fn()}
        onSelectNoOptions={vi.fn()}
        onReorderOptions={onReorderOptions}
      />
    );

    const source = screen.getByText('C').closest('[data-slot="badge"]')!;
    const target = screen.getByText('A').closest('[data-slot="badge"]')!;
    vi.spyOn(target, 'getBoundingClientRect').mockReturnValue({
      left: 0,
      width: 100,
    } as DOMRect);
    const dataTransfer = {
      effectAllowed: 'none',
      dropEffect: 'none',
      setData: vi.fn(),
    } as unknown as DataTransfer;

    fireEvent.dragStart(source, { dataTransfer });
    fireEvent.dragOver(target, { clientX: 75, dataTransfer });
    fireEvent.drop(target, { clientX: 75, dataTransfer });

    expect(onReorderOptions).toHaveBeenCalledWith(['A', 'C', 'B']);
  });

  it('wraps all selected badges on a separate layout row', () => {
    const options = 'ABCDEFG'.split('').map(value => ({ value }));
    render(
      <OptionMultiSelect
        ariaLabel="Columns"
        triggerText="Choose columns"
        options={options}
        selectedOptionIds={new Set(options.map(option => option.value))}
        onToggleOption={vi.fn()}
        onSelectAllOptions={vi.fn()}
        onSelectNoOptions={vi.fn()}
        selectedBadgesLayout="wrap"
      />
    );

    expect(screen.getByRole('combobox').parentElement).toHaveClass('flex-wrap');
    const badge = screen
      .getAllByText('A')
      .find(element => element.closest('[data-slot="badge"]'))
      ?.closest('[data-slot="badge"]');
    expect(badge?.parentElement?.parentElement).toHaveClass('w-full', 'flex-none');
    expect(screen.queryByText('+1 more')).not.toBeInTheDocument();
  });

  it('optionally places the label above a full-width trigger', () => {
    const { rerender } = render(
      <OptionMultiSelect
        label="Columns"
        triggerText="Choose columns"
        options={[]}
        selectedOptionIds={new Set()}
        onToggleOption={vi.fn()}
        onSelectAllOptions={vi.fn()}
        onSelectNoOptions={vi.fn()}
        triggerClassName="flex-1"
      />
    );

    expect(screen.getByText('Columns:').parentElement).toHaveClass('items-center');

    rerender(
      <OptionMultiSelect
        label="Columns"
        labelPosition="above"
        triggerClassName="flex-1"
        triggerText="Choose columns"
        options={[]}
        selectedOptionIds={new Set()}
        onToggleOption={vi.fn()}
        onSelectAllOptions={vi.fn()}
        onSelectNoOptions={vi.fn()}
      />
    );

    expect(screen.getByText('Columns').parentElement).toHaveClass('flex-col', 'items-stretch');
    expect(screen.getByRole('combobox', { name: 'Columns' })).toHaveClass('w-full', 'flex-none');
  });

  it('shows every selected option in the vertical list layout', async () => {
    const user = userEvent.setup();
    const onToggleOption = vi.fn();
    const options = 'ABCDEFG'.split('').map(value => ({ value }));
    render(
      <OptionMultiSelect
        ariaLabel="Columns"
        triggerText="Choose columns"
        options={options}
        selectedOptionIds={new Set(options.map(option => option.value))}
        onToggleOption={onToggleOption}
        onSelectAllOptions={vi.fn()}
        onSelectNoOptions={vi.fn()}
        selectedBadgesLayout="list"
      />
    );

    expect(screen.getAllByRole('listitem')).toHaveLength(options.length);
    expect(screen.queryByText(/more$/)).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Remove G' }));
    expect(onToggleOption).toHaveBeenCalledWith('G');
  });
});
