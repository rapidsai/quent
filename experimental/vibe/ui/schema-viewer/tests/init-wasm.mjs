// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { serveLocalSchemaWasm } from '../../tests/local-wasm.mjs';

serveLocalSchemaWasm(import.meta.resolve('@quent/schema/schema.wasm'));
