// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useEffect } from 'react';
import { toast } from '@quent/components';
import type { QueryBundle } from '@quent/utils';

const warnings = {
  resourceUnits: {
    title: 'Some resource units are unavailable',
    description: 'Affected values are shown without schema units.',
  },
  stateOrder: {
    title: 'Schema state order is unavailable',
    description: 'Data-flow states are shown alphabetically.',
  },
};

type Warning = keyof typeof warnings;
const shownWarnings = new WeakMap<QueryBundle, Set<Warning>>();

export function useQuerySchemaWarning(
  bundle: QueryBundle | undefined,
  warning: Warning,
  active: boolean
) {
  useEffect(() => {
    if (!bundle || !active) {
      return;
    }
    const shown = shownWarnings.get(bundle) ?? new Set<Warning>();
    if (shown.has(warning)) {
      return;
    }
    shown.add(warning);
    shownWarnings.set(bundle, shown);
    toast.add({ type: 'warning', ...warnings[warning] });
  }, [active, bundle, warning]);
}
