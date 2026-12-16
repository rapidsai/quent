// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { renderHook } from '@testing-library/react';
import { toast } from '@quent/components';
import type { QueryBundle } from '@quent/utils';
import { afterEach, expect, it, vi } from 'vite-plus/test';
import { useQuerySchemaWarning } from './useQuerySchemaWarning';

afterEach(() => vi.restoreAllMocks());

it('waits until a fallback is active and warns only once per bundle and fallback', () => {
  const add = vi.spyOn(toast, 'add');
  const bundle = {} as QueryBundle;
  const { rerender, unmount } = renderHook(
    ({ active }) => useQuerySchemaWarning(bundle, 'resourceUnits', active),
    { initialProps: { active: false } }
  );
  expect(add).not.toHaveBeenCalled();

  rerender({ active: true });
  expect(add).toHaveBeenCalledExactlyOnceWith({
    type: 'warning',
    title: 'Some resource units are unavailable',
    description: 'Affected values are shown without schema units.',
  });

  unmount();
  renderHook(() => useQuerySchemaWarning(bundle, 'resourceUnits', true));
  expect(add).toHaveBeenCalledTimes(1);

  renderHook(() => useQuerySchemaWarning(bundle, 'stateOrder', true));
  expect(add).toHaveBeenLastCalledWith({
    type: 'warning',
    title: 'Schema state order is unavailable',
    description: 'Data-flow states are shown alphabetically.',
  });

  renderHook(() => useQuerySchemaWarning({ ...bundle }, 'resourceUnits', true));
  expect(add).toHaveBeenCalledTimes(3);
});
