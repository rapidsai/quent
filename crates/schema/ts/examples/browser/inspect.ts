// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

// From the repository root:
// pixi run --frozen pnpm --dir ui --filter @quent/schema example:browser

import { openSchema, openSchemaFromYaml, type SchemaInspector } from '@quent/schema';
import demoYaml from '../../../../instrumentation-build/example/model.yaml?raw';

// Lists the model's entities, events, and payload fields in schema order.
function describe(schema: SchemaInspector): string {
  const lines = [schema.name];
  for (const entity of schema.entities) {
    // The API exposes separate path segments. Join them for display.
    const path = entity.path;
    lines.push([...path.namespace, path.name].join('::'));
    for (const event of entity.events) {
      lines.push(`  ${event.name}(${event.fields.map(field => field.name).join(', ')})`);
    }
  }
  return lines.join('\n');
}

// Displays the opened schema or its error message.
async function showSchema(output: HTMLElement, open: () => Promise<SchemaInspector>) {
  try {
    const schema = await open();
    output.textContent = describe(schema);
  } catch (error) {
    output.textContent = error instanceof Error ? error.message : String(error);
  }
}

const demo = document.querySelector<HTMLElement>('#schema')!;
void showSchema(demo, () => openSchemaFromYaml(demoYaml));

const input = document.querySelector<HTMLTextAreaElement>('#json')!;
const result = document.querySelector<HTMLElement>('#result')!;
document.querySelector('form')!.addEventListener('submit', event => {
  event.preventDefault();
  // Parse the form text before passing the object to openSchema for validation.
  void showSchema(result, () => openSchema(JSON.parse(input.value)));
});
