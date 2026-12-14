// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useQuerySchema } from '@/contexts/QuerySchemaContext';
import { useMemo, type ReactNode } from 'react';
import { COLOR_REGISTRY_KEYS, ColorRegistryProvider } from '@quent/hooks';
import {
  createColorRegistry,
  createColorRegistryEntry,
  type ColorRegistry,
  type EntityRef,
  type PaletteTheme,
  type QueryBundle,
} from '@quent/utils';

export function QueryColorRegistry({
  queryBundle,
  paletteTheme,
  children,
}: {
  queryBundle: QueryBundle<EntityRef>;
  paletteTheme: PaletteTheme;
  children: ReactNode;
}) {
  const { resourceCapacities, fsmStateNames } = useQuerySchema();
  const registry = useMemo<ColorRegistry>(() => {
    const fsmStates = Array.from(fsmStateNames.values()).flat();

    return createColorRegistry(
      [
        createColorRegistryEntry(
          COLOR_REGISTRY_KEYS.OPERATOR_TYPES,
          queryBundle.unique_operator_names
        ),
        createColorRegistryEntry(
          COLOR_REGISTRY_KEYS.RESOURCE_TYPES,
          Object.keys(queryBundle.entities.resource_types)
        ),
        createColorRegistryEntry(COLOR_REGISTRY_KEYS.FSM_TYPES, Array.from(fsmStateNames.keys())),
        createColorRegistryEntry(
          COLOR_REGISTRY_KEYS.CAPACITIES,
          Array.from(resourceCapacities.values()).flatMap(capacities =>
            capacities.map(capacity => capacity.name)
          )
        ),
        createColorRegistryEntry(COLOR_REGISTRY_KEYS.FSM_STATES, fsmStates),
      ],
      paletteTheme
    );
  }, [fsmStateNames, paletteTheme, queryBundle, resourceCapacities]);
  return <ColorRegistryProvider registry={registry}>{children}</ColorRegistryProvider>;
}
