// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { readFile } from 'node:fs/promises';
import { init } from '@quent/schema';

const wasm = await readFile(new URL(import.meta.resolve('@quent/schema/schema.wasm')));
await init({ module_or_path: wasm });
