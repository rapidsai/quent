// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vite-plus/test';
import { useQuerySchema } from './QuerySchemaContext';
import { QuerySchemaProvider } from './QuerySchemaProvider';

const { inspectQuerySchema } = vi.hoisted(() => ({ inspectQuerySchema: vi.fn() }));
vi.mock('@/lib/querySchema', () => ({ inspectQuerySchema }));

type Bundle = Parameters<typeof QuerySchemaProvider>[0]['bundle'];

function ErrorText() {
  return <div>{useQuerySchema().error ?? 'no error'}</div>;
}

afterEach(() => vi.restoreAllMocks());

it('logs the original error when schema inspection fails', async () => {
  const failure = new Error('WASM unavailable');
  inspectQuerySchema.mockRejectedValueOnce(failure);
  const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});

  render(
    <QuerySchemaProvider bundle={{} as Bundle}>
      <ErrorText />
    </QuerySchemaProvider>
  );

  await waitFor(() => expect(screen.getByText('Error: WASM unavailable')).toBeInTheDocument());
  expect(consoleError).toHaveBeenCalledWith('Query schema inspection failed:', failure);
});
