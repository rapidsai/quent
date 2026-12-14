// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { createContext, useContext } from 'react';
import type { QuerySchema } from '@/lib/querySchema';

export interface QuerySchemaState extends QuerySchema {
  error: string | null;
  isReady: boolean;
}

export const EMPTY_QUERY_SCHEMA: QuerySchemaState = {
  error: null,
  isReady: false,
  resourceCapacities: new Map(),
  resourceErrors: new Map(),
  fsmStateNames: new Map(),
  capacitiesForResource: () => undefined,
};

export const QuerySchemaContext = createContext(EMPTY_QUERY_SCHEMA);

export function useQuerySchema() {
  return useContext(QuerySchemaContext);
}
