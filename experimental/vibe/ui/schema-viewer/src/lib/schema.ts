// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type {
  DataTypeView,
  EntityView,
  RecordView as SchemaRecord,
  SchemaInspector,
} from '@quent/schema';
import type { SchemaPath as Path } from './types';

import type {
  EntityGraphModel,
  EntityGraphConfig,
  EntityReference,
  FsmTopology,
  ResourceConsumer,
  ResourceDefinition,
} from './types';

export function pathValue({ namespace, name }: Path): Path {
  return { namespace, name };
}

export function pathKey(path: Path): string {
  return [...path.namespace, path.name].join('::');
}

export function samePath(left: Path, right: Path): boolean {
  return pathKey(left) === pathKey(right);
}

export function buildEntityGraph(schema: SchemaInspector | null): EntityGraphModel {
  if (!schema) {
    return { nodes: [], references: [] };
  }

  const records = new Map(schema.records.map(record => [pathKey(record.path), record]));
  const references: EntityReference[] = [];

  const entities = schema.entities;
  for (const entity of entities) {
    collectEntityReferences(entity, records, references);
  }

  return {
    nodes: entities.map(entity => {
      const path = pathValue(entity.path);
      const resource = entity.resource;
      return {
        id: pathKey(path),
        path,
        eventCount: entity.events.length,
        referenceCount: references.filter(reference => pathKey(reference.source) === pathKey(path))
          .length,
        fsm: parseFsm(entity) !== null,
        resource: resource !== undefined,
      };
    }),
    references,
  };
}

function collectEntityReferences(
  entity: EntityView,
  records: Map<string, SchemaRecord>,
  output: EntityReference[]
): void {
  for (const event of entity.events) {
    for (const field of event.fields) {
      collectTypeReferences({
        type: field.dataType,
        source: pathValue(entity.path),
        event: event.name,
        fieldPath: [field.name],
        records,
        visitedRecords: new Set(),
        output,
      });
    }
  }
}

interface CollectTypeReferencesInput {
  type: DataTypeView;
  source: Path;
  event: string;
  fieldPath: string[];
  records: Map<string, SchemaRecord>;
  visitedRecords: Set<string>;
  output: EntityReference[];
}

function collectTypeReferences(input: CollectTypeReferencesInput): void {
  const { type } = input;
  const element = type.elementType;
  if (element) {
    collectTypeReferences({ ...input, type: element });
    return;
  }
  const record = type.recordPath;
  if (record) {
    collectRecordReferences(record, input);
    return;
  }
  if (type.kind !== 'entityRef') return;
  const target = type.referenceTarget;
  const tree = type.isTreeReference;
  input.output.push({
    id: [pathKey(input.source), input.event, input.fieldPath.join('.'), input.output.length].join(
      ':'
    ),
    source: input.source,
    target: target ? pathValue(target) : null,
    event: input.event,
    fieldPath: input.fieldPath,
    tree,
  });

  const data = type.referenceData;
  if (data) {
    collectTypeReferences({
      ...input,
      type: data,
      fieldPath: [...input.fieldPath, '$data'],
    });
  }
}

function collectRecordReferences(path: Path, input: CollectTypeReferencesInput): void {
  const key = pathKey(path);
  if (input.visitedRecords.has(key)) {
    return;
  }
  const record = input.records.get(key);
  if (!record) {
    return;
  }

  const visitedRecords = new Set(input.visitedRecords);
  visitedRecords.add(key);
  for (const field of record.fields) {
    collectTypeReferences({
      ...input,
      type: field.dataType,
      fieldPath: [...input.fieldPath, field.name],
      visitedRecords,
    });
  }
}

export function parseFsm(entity: EntityView): FsmTopology | null {
  const fsm = entity.fsm;
  if (!fsm) return null;
  const transitions = fsm.transitions.map(({ source, target }) => ({ source, target }));
  const states = fsm.states;
  const explicitExit =
    states.some(state => state.name === 'exit') &&
    transitions.some(transition => transition.target === 'exit');
  return {
    initialState: fsm.initialState,
    states: states.filter(state => !explicitExit || state.name !== 'exit').map(state => state.name),
    transitions: transitions.filter(transition => !explicitExit || transition.target !== 'exit'),
    exitStates: [
      ...new Set([
        ...transitions
          .filter(transition => explicitExit && transition.target === 'exit')
          .map(transition => transition.source),
        ...states
          .filter(state => state.isFinal && (!explicitExit || state.name !== 'exit'))
          .map(state => state.name),
      ]),
    ],
  };
}

export function buildResources(schema: SchemaInspector | null): ResourceDefinition[] {
  if (!schema) {
    return [];
  }

  const recordRoles = new Map<
    string,
    { kind: 'usage' | 'bounds'; resource: Path; fields: string[]; record: Path }
  >();
  for (const record of schema.records) {
    const role = record.resource;
    if (role) {
      recordRoles.set(pathKey(record.path), {
        kind: role.kind,
        resource: pathValue(role.resource),
        record: pathValue(record.path),
        fields: record.fields.map(field => field.name),
      });
    }
  }

  const consumers = collectResourceConsumers(schema, recordRoles);
  return schema.entities.flatMap(entity => {
    const role = entity.resource;
    if (!role) {
      return [];
    }
    const related = Array.from(recordRoles.values()).filter(record =>
      samePath(record.resource, entity.path)
    );
    return [
      {
        resource: pathValue(entity.path),
        capacities: role.capacities.map(({ name, kind, bounded }) => ({ name, kind, bounded })),
        usages: related
          .filter(record => record.kind === 'usage')
          .map(record => ({
            record: record.record,
            fields: record.fields,
            consumers: consumers.get(pathKey(record.record)) ?? [],
          })),
        bounds: related
          .filter(record => record.kind === 'bounds')
          .map(record => ({
            record: record.record,
            fields: record.fields,
            consumers: consumers.get(pathKey(record.record)) ?? [],
          })),
      },
    ];
  });
}

function collectResourceConsumers(
  schema: SchemaInspector,
  roles: Map<string, unknown>
): Map<string, ResourceConsumer[]> {
  const output = new Map<string, ResourceConsumer[]>();
  const records = new Map(schema.records.map(record => [pathKey(record.path), record]));
  for (const entity of schema.entities) {
    for (const event of entity.events) {
      for (const field of event.fields) {
        collectResourceConsumerFromType({
          type: field.dataType,
          entity: pathValue(entity.path),
          event: event.name,
          fieldPath: [field.name],
          records,
          roles,
          inEntityReference: false,
          visited: new Set(),
          output,
        });
      }
    }
  }
  return output;
}

interface CollectResourceConsumerInput {
  type: DataTypeView;
  entity: Path;
  event: string;
  fieldPath: string[];
  records: Map<string, SchemaRecord>;
  roles: Map<string, unknown>;
  inEntityReference: boolean;
  visited: Set<string>;
  output: Map<string, ResourceConsumer[]>;
}

function collectResourceConsumerFromType(input: CollectResourceConsumerInput): void {
  const { type } = input;
  const element = type.elementType;
  if (element) {
    collectResourceConsumerFromType({ ...input, type: element });
    return;
  }
  const data = type.referenceData;
  if (data) {
    collectResourceConsumerFromType({ ...input, type: data, inEntityReference: true });
    return;
  }
  const recordPath = type.recordPath;
  if (!recordPath) return;
  const recordKey = pathKey(recordPath);
  if (input.inEntityReference && input.roles.has(recordKey)) {
    const values = input.output.get(recordKey) ?? [];
    values.push({
      entity: input.entity,
      event: input.event,
      fieldPath: input.fieldPath,
    });
    input.output.set(recordKey, values);
  }
  if (input.visited.has(recordKey)) {
    return;
  }
  const record = input.records.get(recordKey);
  if (!record) {
    return;
  }
  const visited = new Set(input.visited);
  visited.add(recordKey);
  for (const field of record.fields) {
    collectResourceConsumerFromType({
      ...input,
      type: field.dataType,
      fieldPath: [...input.fieldPath, field.name],
      visited,
    });
  }
}

export function formatDataType(type: DataTypeView): string {
  const element = type.elementType;
  if (element) return `${type.kind === 'list' ? 'List' : 'Option'}<${formatDataType(element)}>`;
  const record = type.recordPath;
  if (record) return pathKey(record);
  if (type.kind !== 'entityRef') return type.kind;
  const target = type.referenceTarget;
  const data = type.referenceData;
  return `EntityRef<${target ? pathKey(target) : 'any'}${data ? ', ' + formatDataType(data) : ''}>`;
}

export interface DataTypePart {
  kind: 'syntax' | 'type' | 'reference' | 'reference-label' | 'reference-target' | 'none';
  value: string;
}

export function dataTypeParts(type: DataTypeView): DataTypePart[] {
  const parts: DataTypePart[] = [];
  collectDataTypeParts(type, parts);
  return parts;
}

function collectDataTypeParts(type: DataTypeView, parts: DataTypePart[]): void {
  const element = type.elementType;
  if (element) {
    parts.push({ kind: 'syntax', value: type.kind === 'list' ? 'List<' : 'Option<' });
    collectDataTypeParts(element, parts);
    parts.push({ kind: 'syntax', value: '>' });
    return;
  }
  if (type.kind !== 'entityRef') {
    const record = type.recordPath;
    parts.push({ kind: 'type', value: record ? pathKey(record) : type.kind });
    return;
  }
  const target = type.referenceTarget;
  parts.push(
    { kind: 'reference', value: 'Ref' },
    { kind: 'reference-label', value: 'target:' },
    {
      kind: 'reference-target',
      value: target ? pathKey(target) : 'any',
    },
    { kind: 'reference-label', value: 'data:' }
  );
  const data = type.referenceData;
  if (data) {
    collectDataTypeParts(data, parts);
  } else {
    parts.push({ kind: 'none', value: 'none' });
  }
}

export function referenceLabel(reference: EntityReference): string {
  return `${reference.event}.${reference.fieldPath.join('.')}`;
}

export function referenceMatchesFilter(
  reference: EntityReference,
  filter: NonNullable<EntityGraphConfig['references']>
): boolean {
  if (filter === 'all') return true;
  if (filter === 'tree') return reference.tree;
  if (filter === 'typed') return reference.target !== null;
  return reference.target === null;
}
