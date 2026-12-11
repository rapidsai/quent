// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { openSchema, type SchemaInspector } from '@quent/schema';
import { ALL_FSMS, type CapacityDecl, type QueryBundle, type QueryEntities } from '@quent/utils';

export interface QuerySchema {
  inspector: SchemaInspector;
  resourceCapacities: ReadonlyMap<string, readonly CapacityDecl[]>;
  fsmStateNames: ReadonlyMap<string, readonly string[]>;
  capacitiesForResource(resourceId: string): readonly CapacityDecl[] | undefined;
}

function readView<T extends { free(): void }, R>(view: T, read: (view: T) => R): R {
  try {
    return read(view);
  } finally {
    view.free();
  }
}

export async function inspectQuerySchema(bundle: {
  schema: QueryBundle['schema'];
  entities: Pick<QueryEntities, 'resources' | 'resource_types' | 'recorded_fsm_paths'>;
}): Promise<QuerySchema> {
  const inspector = await openSchema(bundle.schema);
  const { resources } = bundle.entities;
  const resourceTypes = Object.entries(bundle.entities.resource_types);
  const resourceCapacities = new Map(
    resourceTypes.map(([key, presentation]) => {
      const path = presentation.schema_path;
      const entity = inspector.entity(path);
      const resource = entity && readView(entity, view => view.resource);
      if (!resource) {
        throw new Error(
          `Query bundle resource type "${key}" has no resource declaration at "${path}".`
        );
      }

      const capacities = readView(resource, (definition): CapacityDecl[] => {
        const quantities = presentation.capacity_quantities;
        // The analyzer reports unit-resource occupancy under the implicit "unit" capacity.
        if (definition.isUnit) {
          return [{ name: 'unit', kind: 'Occupancy', quantity: quantities.unit }];
        }
        return definition.capacities.map(capacity =>
          readView(capacity, ({ name, kind }) => ({
            name,
            kind: kind === 'rate' ? 'Rate' : 'Occupancy',
            quantity: Object.prototype.hasOwnProperty.call(quantities, name)
              ? quantities[name]
              : undefined,
          }))
        );
      });
      return [key, capacities];
    })
  );

  // Seed the color registry from the schema so recordings of the same model use the same palette.
  const fsmStateNames = new Map<string, readonly string[]>();
  for (const entity of inspector.entities) {
    readView(entity, view => {
      const fsm = view.fsm;
      if (fsm) {
        const states = readView(fsm, definition =>
          definition.states.map(state => readView(state, view => view.name))
        );
        const path = readView(view.path, path => path.toString());
        fsmStateNames.set(path, states);
      }
    });
  }

  const referencedFsmPaths = new Set([
    ...bundle.entities.recorded_fsm_paths,
    ...resourceTypes.flatMap(([, presentation]) =>
      presentation.display_order.flatMap(selection =>
        selection === ALL_FSMS ? [] : [selection.Type]
      )
    ),
  ]);
  for (const path of referencedFsmPaths) {
    if (!fsmStateNames.has(path)) {
      throw new Error(`Query bundle references an unknown FSM path "${path}".`);
    }
  }

  return {
    inspector,
    resourceCapacities,
    fsmStateNames,
    capacitiesForResource(resourceId) {
      const type = resources[resourceId]?.type_name;
      return type ? resourceCapacities.get(type) : undefined;
    },
  };
}
