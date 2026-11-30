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

  it('allows selected badges to use a separate layout row', () => {
    render(
      <OptionMultiSelect
        ariaLabel="Columns"
        triggerText="Choose columns"
        options={[{ value: 'A' }]}
        selectedOptionIds={new Set(['A'])}
        onToggleOption={vi.fn()}
        onSelectAllOptions={vi.fn()}
        onSelectNoOptions={vi.fn()}
        badgesClassName="basis-full"
      />
    );

    const badge = screen
      .getAllByText('A')
      .find(element => element.closest('[data-slot="badge"]'))
      ?.closest('[data-slot="badge"]');
    expect(badge?.parentElement?.parentElement).toHaveClass('basis-full');
  });
});
