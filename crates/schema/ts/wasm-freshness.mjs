// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { existsSync, readdirSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';

// Build output and dependency folders never feed the WASM build.
const IGNORED_DIRECTORIES = new Set(['.git', 'dist', 'node_modules', 'target']);

function newestMtimeMs(path) {
  if (!existsSync(path)) {
    return 0;
  }
  const stats = statSync(path);
  if (!stats.isDirectory()) {
    return stats.mtimeMs;
  }
  // Only file times count. Removing a file also means editing the code that uses it.
  let newest = 0;
  for (const entry of readdirSync(path, { withFileTypes: true })) {
    if (entry.isDirectory() && IGNORED_DIRECTORIES.has(entry.name)) {
      continue;
    }
    newest = Math.max(newest, newestMtimeMs(join(path, entry.name)));
  }
  return newest;
}

/**
 * True when every output exists and is strictly newer than every input.
 * Inputs are files or directories; directories are searched recursively.
 * A same-time tie counts as out of date, so a stale build is never reused.
 */
export function isBuildCurrent(outputs, inputs) {
  if (!outputs.every(output => existsSync(output))) {
    return false;
  }
  const oldestOutput = Math.min(...outputs.map(output => statSync(output).mtimeMs));
  return oldestOutput > Math.max(0, ...inputs.map(newestMtimeMs));
}

/**
 * Directories of a workspace package and every workspace package it depends on.
 * `packages` is the `packages` list from `cargo metadata --no-deps`, which marks
 * workspace dependencies with a `path`.
 */
export function workspaceDependencyDirs(packages, rootName) {
  const byName = new Map(packages.map(pkg => [pkg.name, pkg]));
  if (!byName.has(rootName)) {
    throw new Error(`Package "${rootName}" is not in the workspace`);
  }
  const seen = new Set();
  const visit = name => {
    const pkg = byName.get(name);
    if (!pkg || seen.has(name)) {
      return;
    }
    seen.add(name);
    for (const dependency of pkg.dependencies) {
      if (dependency.path) {
        visit(dependency.name);
      }
    }
  };
  visit(rootName);
  return [...seen].map(name => dirname(byName.get(name).manifest_path));
}
