// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { SchemaInspector } from '@quent/schema';
import type { CapacityDecl, QueryBundle, QueryEntities } from '@quent/utils';

export interface QuerySchema {
  resourceCapacities: ReadonlyMap<string, readonly CapacityDecl[]>;
  resourceErrors: ReadonlyMap<string, string>;
  fsmStateNames: ReadonlyMap<string, readonly string[]>;
  capacitiesForResource(resourceId: string): readonly CapacityDecl[] | undefined;
}

interface SchemaBundle {
  schema: QueryBundle['schema'];
  entities: Pick<QueryEntities, 'resources' | 'resource_types'>;
}

const inspectionCache = new WeakMap<SchemaBundle, Promise<QuerySchema>>();

export function inspectQuerySchema(bundle: SchemaBundle): Promise<QuerySchema> {
  const cached = inspectionCache.get(bundle);
  if (cached) {
    return cached;
  }
  const inspection = loadQuerySchema(bundle).catch((error: unknown) => {
    inspectionCache.delete(bundle);
    throw error;
  });
  inspectionCache.set(bundle, inspection);
  return inspection;
}

async function loadQuerySchema(bundle: SchemaBundle): Promise<QuerySchema> {
  const { openSchema } = await import('@quent/schema');
  return readView(await openSchema(bundle.schema), inspector =>
    deriveQuerySchema(bundle, inspector)
  );
}

function readView<T extends { free(): void }, R>(view: T, read: (view: T) => R): R {
  try {
    return read(view);
  } finally {
    view.free();
  }
}

function deriveQuerySchema(bundle: SchemaBundle, inspector: SchemaInspector): QuerySchema {
  const { resources } = bundle.entities;
  const recordedResourceTypes = new Set(
    Object.values(resources).map(resource => resource?.type_name)
  );
  const resourceCapacities = new Map<string, readonly CapacityDecl[]>();
  const resourceErrors = new Map<string, string>();
  for (const [key, presentation] of Object.entries(bundle.entities.resource_types)) {
    if (!presentation) {
      continue;
    }
    const path = presentation.schema_path;
    const entity = typeof path === 'string' ? inspector.entity(path) : undefined;
    const resource = entity && readView(entity, view => view.resource);
    if (!resource) {
      continue;
    }

    resourceCapacities.set(
      key,
      readView(resource, (definition): CapacityDecl[] => {
        const quantities = presentation.capacity_quantities ?? {};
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
      })
    );
  }
  for (const type of recordedResourceTypes) {
    if (type && !resourceCapacities.has(type)) {
      const path = bundle.entities.resource_types[type]?.schema_path;
      resourceErrors.set(
        type,
        path
          ? `Resource type "${type}" has no schema declaration at "${path}".`
          : `Resource type "${type}" has no schema path.`
      );
    }
  }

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

  return {
    resourceCapacities,
    resourceErrors,
    fsmStateNames,
    capacitiesForResource(resourceId) {
      const type = resources[resourceId]?.type_name;
      return type ? resourceCapacities.get(type) : undefined;
    },
  };
}
