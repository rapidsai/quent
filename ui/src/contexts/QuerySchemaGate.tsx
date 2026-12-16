// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { ReactNode } from 'react';
import { LoadingOverlay } from '@quent/components';
import { useQuerySchema } from './QuerySchemaContext';

/** True once schema inspection has either finished or failed. */
export function useQuerySchemaSettled(): boolean {
  const { isReady, error } = useQuerySchema();
  return isReady || error !== null;
}

/**
 * Holds back views that depend on schema colors and units until inspection settles, so they do
 * not paint with fallback values and change afterwards. A failed inspection also counts as
 * settled, so the views stay usable.
 */
export function QuerySchemaGate({ label, children }: { label: string; children: ReactNode }) {
  if (!useQuerySchemaSettled()) {
    return (
      <div className="relative h-full min-h-[200px] w-full">
        <LoadingOverlay label={label} />
      </div>
    );
  }
  return children;
}
