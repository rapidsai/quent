// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import init, { SchemaInspector } from './quent_schema_wasm.js';

// Only re-export the types used to inspect schemas.
export type {
  AnnotationEntry,
  AnnotationsView,
  DagRoleKind,
  DataTypeKind,
  DataTypeView,
  EntityView,
  EventCardinality,
  EventView,
  FieldView,
  FsmStateView,
  FsmTransition,
  FsmView,
  LogDefinition,
  MetricDefinition,
  OsRole,
  OsRoleField,
  RecordView,
  ResourceCapacity,
  ResourceCapacityKind,
  ResourceDefinition,
  ResourceRecord,
  ResourceRecordKind,
  ResourceUsage,
  SchemaInspector,
  SchemaPath,
} from './quent_schema_wasm.js';

/**
 * Opens a schema from a parsed JSON object.
 *
 * After decoding, this applies the same base and built-in constraint checks as
 * {@link openSchemaFromYaml}. Unknown annotations are preserved as opaque data.
 *
 * @throws The promise rejects if any of the following occurs:
 * - The WebAssembly module cannot be loaded or initialized.
 * - The input cannot be decoded as a Quent schema or fails schema validation.
 */
export async function openSchema(schema: unknown): Promise<SchemaInspector> {
  if (typeof schema === 'string') {
    throw new TypeError(
      'Expected a schema object. For YAML text, use openSchemaFromYaml. For JSON text, call JSON.parse first.'
    );
  }
  if (schema === null || typeof schema !== 'object' || Array.isArray(schema)) {
    throw new TypeError('Expected a schema object.');
  }
  await init();
  return SchemaInspector.open(JSON.stringify(schema));
}

/**
 * Opens a schema from Quent YAML source text.
 *
 * @throws The promise rejects if any of the following occurs:
 * - The WebAssembly module cannot be loaded or initialized.
 * - The source cannot be parsed as a Quent YAML model or specifies an unsupported version.
 * - The model fails schema validation.
 */
export async function openSchemaFromYaml(source: string): Promise<SchemaInspector> {
  await init();
  return SchemaInspector.openFromYaml(source);
}
