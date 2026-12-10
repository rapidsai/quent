// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';

export function serveLocalSchemaWasm(file) {
  const wasmPath = fileURLToPath(file);
  const fetch = globalThis.fetch;

  globalThis.fetch = async (input, options) => {
    if (
      input instanceof URL &&
      input.pathname.endsWith('/quent_schema_wasm_bg.wasm')
    ) {
      return new Response(await readFile(wasmPath), {
        headers: { 'Content-Type': 'application/wasm' },
      });
    }

    return fetch(input, options);
  };
}
