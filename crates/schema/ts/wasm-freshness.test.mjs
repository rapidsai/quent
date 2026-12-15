// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, test } from 'node:test';
import { isBuildCurrent, workspaceDependencyDirs } from './wasm-freshness.mjs';

let root;

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'wasm-freshness-'));
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

function file(path, seconds) {
  const full = join(root, path);
  mkdirSync(join(full, '..'), { recursive: true });
  writeFileSync(full, '');
  utimesSync(full, seconds, seconds);
  return full;
}

await test('is not current when an output is missing', () => {
  const input = file('crate/src/lib.rs', 100);
  assert.equal(isBuildCurrent([join(root, 'dist/out.wasm')], [input]), false);
});

await test('is current when every output is newer than every input', () => {
  const inputs = [file('crate/src/lib.rs', 100), file('crate/src/nested/mod.rs', 110)];
  const outputs = [file('dist/a.wasm', 200), file('dist/a.js', 210)];
  assert.equal(isBuildCurrent(outputs, [join(root, 'crate'), ...inputs]), true);
});

await test('is not current when a file inside an input directory is newer than an output', () => {
  file('crate/src/nested/mod.rs', 300);
  const outputs = [file('dist/a.wasm', 200), file('dist/a.js', 210)];
  assert.equal(isBuildCurrent(outputs, [join(root, 'crate')]), false);
});

await test('compares against the oldest output', () => {
  const input = file('crate/src/lib.rs', 205);
  const outputs = [file('dist/a.wasm', 200), file('dist/a.js', 210)];
  assert.equal(isBuildCurrent(outputs, [input]), false);
});

await test('is not current when an input has the same time as an output', () => {
  const input = file('crate/src/lib.rs', 200);
  const output = file('dist/a.wasm', 200);
  assert.equal(isBuildCurrent([output], [input]), false);
});

await test('ignores build artifacts and dependencies inside input directories', () => {
  file('crate/src/lib.rs', 100);
  file('crate/target/debug/junk', 900);
  file('crate/node_modules/pkg/index.js', 900);
  const output = file('dist/a.wasm', 200);
  assert.equal(isBuildCurrent([output], [join(root, 'crate')]), true);
});

await test('skips inputs that do not exist', () => {
  const output = file('dist/a.wasm', 200);
  assert.equal(isBuildCurrent([output], [join(root, 'Cargo.lock')]), true);
});

await test('finds the directories of a package and its workspace dependencies', () => {
  const pkg = (name, dependencies = []) => ({
    name,
    manifest_path: `/ws/${name}/Cargo.toml`,
    dependencies,
  });
  const packages = [
    pkg('app', [
      { name: 'lib-a', path: '/ws/lib-a' },
      { name: 'serde', path: null },
    ]),
    pkg('lib-a', [{ name: 'lib-b', path: '/ws/lib-b' }]),
    pkg('lib-b', [{ name: 'lib-a', path: '/ws/lib-a' }]),
    pkg('unrelated'),
  ];
  assert.deepEqual(workspaceDependencyDirs(packages, 'app').sort(), [
    '/ws/app',
    '/ws/lib-a',
    '/ws/lib-b',
  ]);
});

await test('rejects an unknown root package', () => {
  assert.throws(() => workspaceDependencyDirs([], 'app'), /app/);
});
