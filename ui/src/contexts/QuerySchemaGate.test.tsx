// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { render, screen } from '@testing-library/react';
import { expect, it } from 'vite-plus/test';
import {
  EMPTY_QUERY_SCHEMA,
  QuerySchemaContext,
  type QuerySchemaState,
} from './QuerySchemaContext';
import { QuerySchemaGate } from './QuerySchemaGate';

function renderGate(schema: QuerySchemaState) {
  return render(
    <QuerySchemaContext.Provider value={schema}>
      <QuerySchemaGate label="Loading schema…">
        <div>Query content</div>
      </QuerySchemaGate>
    </QuerySchemaContext.Provider>
  );
}

it('holds back its children while the schema is loading', () => {
  renderGate(EMPTY_QUERY_SCHEMA);
  expect(screen.queryByText('Query content')).not.toBeInTheDocument();
  expect(screen.getByText('Loading schema…')).toBeInTheDocument();
});

it('shows its children once the schema is ready', () => {
  renderGate({ ...EMPTY_QUERY_SCHEMA, isReady: true });
  expect(screen.getByText('Query content')).toBeInTheDocument();
});

it('shows its children when schema loading failed, so the page stays usable', () => {
  renderGate({ ...EMPTY_QUERY_SCHEMA, error: 'WASM unavailable' });
  expect(screen.getByText('Query content')).toBeInTheDocument();
});
