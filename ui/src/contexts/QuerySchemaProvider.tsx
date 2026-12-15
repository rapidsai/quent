// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useEffect, useState, type ReactNode } from 'react';
import { inspectQuerySchema } from '@/lib/querySchema';
import {
  EMPTY_QUERY_SCHEMA,
  QuerySchemaContext,
  type QuerySchemaState,
} from './QuerySchemaContext';

type SchemaBundle = Parameters<typeof inspectQuerySchema>[0];

export function QuerySchemaProvider({
  bundle,
  children,
}: {
  bundle: SchemaBundle | undefined;
  children: ReactNode;
}) {
  const [result, setResult] = useState<{ bundle: SchemaBundle; value: QuerySchemaState }>();

  useEffect(() => {
    if (!bundle) {
      return;
    }
    let active = true;
    const publish = (value: QuerySchemaState) => {
      if (active) {
        setResult({ bundle, value });
      }
    };
    void inspectQuerySchema(bundle).then(
      schema => publish({ ...schema, error: null, isReady: true }),
      (error: unknown) => {
        // The context only keeps the message, so log the original error for its stack.
        console.error('Query schema inspection failed:', error);
        publish({ ...EMPTY_QUERY_SCHEMA, error: String(error) });
      }
    );
    return () => {
      active = false;
    };
  }, [bundle]);

  const value = result && result.bundle === bundle ? result.value : EMPTY_QUERY_SCHEMA;
  return <QuerySchemaContext.Provider value={value}>{children}</QuerySchemaContext.Provider>;
}
