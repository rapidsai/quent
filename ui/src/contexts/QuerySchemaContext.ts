// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { createContext, useContext } from 'react';
import type { QuerySchema } from '@/lib/querySchema';

export const QuerySchemaContext = createContext<
  Omit<QuerySchema, 'inspector'> & { inspector: QuerySchema['inspector'] | null }
>({
  inspector: null,
  resourceCapacities: new Map(),
  fsmStateNames: new Map(),
  capacitiesForResource: () => undefined,
});

export function useQuerySchema() {
  return useContext(QuerySchemaContext);
}
