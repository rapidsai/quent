// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { execFileSync } from 'node:child_process';
import { join } from 'node:path';

const target = 'wasm32-unknown-unknown';
// CI can set CARGO_TARGET_DIR to a cached directory outside the checkout.
// Ask Cargo for the output directory so wasm-bindgen uses the current build.
const { target_directory: targetDirectory } = JSON.parse(
  execFileSync('cargo', ['metadata', '--locked', '--no-deps', '--format-version', '1'], {
    encoding: 'utf8',
  })
);

execFileSync(
  'cargo',
  ['build', '--locked', '--release', '--target', target, '-p', 'quent-schema-wasm'],
  {
    stdio: 'inherit',
  }
);

const wasm = join(targetDirectory, target, 'release', 'quent_schema_wasm.wasm');
execFileSync('wasm-bindgen', [wasm, '--target', 'web', '--out-dir', 'dist'], { stdio: 'inherit' });
