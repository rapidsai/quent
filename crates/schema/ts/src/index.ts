// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

/// <reference lib="esnext.disposable" preserve="true" />

import initialize, {
  type AnnotationsView,
  type EntityView,
  type RecordView,
  SchemaInspector as WasmSchemaInspector,
  SchemaPath,
} from './quent_schema_wasm.js';

export type { SchemaInspector };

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
  SchemaPath,
} from './quent_schema_wasm.js';

/**
 * Loads the schema bindings from an optional WebAssembly source.
 *
 * The schema-opening functions load the bundled module automatically. Call
 * this first to use a URL, bytes, or a compiled module of your choice.
 * Concurrent calls share the pending load and later calls reuse the instance.
 *
 * @throws The promise rejects if the module cannot be loaded or initialized.
 */
export async function init(source?: URL | BufferSource | WebAssembly.Module): Promise<void> {
  await initialize(source === undefined ? undefined : { module_or_path: source });
}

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
  return new SchemaInspector(WasmSchemaInspector.open(JSON.stringify(schema)));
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
  return new SchemaInspector(WasmSchemaInspector.openFromYaml(source));
}

/** Read-only access to a validated schema. */
class SchemaInspector {
  readonly #schema: WasmSchemaInspector;

  constructor(schema: WasmSchemaInspector) {
    this.#schema = schema;
  }

  /** The name of the application event model. */
  get name(): string {
    return this.#schema.name;
  }

  /** Annotations attached to the schema as a whole. */
  get annotations(): AnnotationsView {
    return this.#schema.annotations;
  }

  /** All entity declarations in schema order. */
  get entities(): EntityView[] {
    return this.#schema.entities;
  }

  /** All record declarations in schema order. */
  get records(): RecordView[] {
    return this.#schema.records;
  }

  /** Finds an entity by qualified name, path segments, or a previously returned path. */
  entity(path: string | readonly string[] | SchemaPath): EntityView | undefined {
    return this.#lookup(path, validated => this.#schema.entity(validated));
  }

  /** Finds a record by qualified name, path segments, or a previously returned path. */
  record(path: string | readonly string[] | SchemaPath): RecordView | undefined {
    return this.#lookup(path, validated => this.#schema.record(validated));
  }

  /** Releases this inspector. Previously obtained views remain usable. */
  free(): void {
    this.#schema.free();
  }

  declare [Symbol.dispose]: () => void;

  #lookup<T>(
    path: string | readonly string[] | SchemaPath,
    find: (validated: SchemaPath) => T | undefined
  ): T | undefined {
    if (path instanceof SchemaPath) {
      return find(path);
    }
    const parsed =
      typeof path === 'string'
        ? SchemaPath.tryFromString(path)
        : SchemaPath.tryFromSegments([...path]);
    if (!parsed) {
      return undefined;
    }
    try {
      return find(parsed);
    } finally {
      parsed.free();
    }
  }
}

if (Symbol.dispose) {
  SchemaInspector.prototype[Symbol.dispose] = function (this: SchemaInspector) {
    this.free();
  };
}
