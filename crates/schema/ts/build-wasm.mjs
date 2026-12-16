// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { isBuildCurrent, workspaceDependencyDirs } from './wasm-freshness.mjs';

const target = 'wasm32-unknown-unknown';
const schemaPackage = 'quent-schema-wasm';

// Cargo metadata honors CARGO_TARGET_DIR, including in nested viewer builds.
const {
  target_directory: targetDirectory,
  workspace_root: workspaceRoot,
  packages,
} = JSON.parse(
  execFileSync('cargo', ['metadata', '--locked', '--no-deps', '--format-version', '1'], {
    encoding: 'utf8',
  })
);
const requirement = packages
  .find(pkg => pkg.name === schemaPackage)
  ?.dependencies.find(dep => dep.name === 'wasm-bindgen')?.req;
if (!requirement?.startsWith('=')) {
  throw new Error(`${schemaPackage} must pin an exact wasm-bindgen version`);
}
const bindgenVersion = requirement.slice(1);

// Skip the build when the output is newer than the schema crates and their workspace
// dependencies. Pass --force to rebuild anyway, for example after changing the Rust toolchain.
const outputs = ['quent_schema_wasm_bg.wasm', 'quent_schema_wasm.js'].map(file =>
  join('dist', file)
);
const inputs = [
  join(workspaceRoot, 'Cargo.toml'),
  join(workspaceRoot, 'Cargo.lock'),
  new URL('build-wasm.mjs', import.meta.url).pathname,
  ...workspaceDependencyDirs(packages, schemaPackage),
];
if (!process.argv.includes('--force') && isBuildCurrent(outputs, inputs)) {
  console.log('Quent schema WASM is up to date. Pass --force to rebuild it.');
  process.exit(0);
}

function missingTool(message, installCommand) {
  console.error(
    `Cannot build the Quent schema WASM: ${message}\n` +
      `Use the Pixi environment for this Quent revision, or run: ${installCommand}`
  );
  process.exit(1);
}

const rustc = process.env.RUSTC || 'rustc';
const targetLibDir = execFileSync(rustc, ['--print', 'target-libdir', '--target', target], {
  encoding: 'utf8',
}).trim();
if (
  !existsSync(targetLibDir) ||
  !readdirSync(targetLibDir).some(file => /^libstd-.+\.rlib$/.test(file))
) {
  missingTool(
    `Rust standard library for ${target} is not installed.`,
    `rustup target add ${target}`
  );
}

const bindgen = spawnSync('wasm-bindgen', ['--version'], { encoding: 'utf8' });
const installedVersion = bindgen.stdout?.trim();
if (bindgen.status !== 0 || installedVersion !== `wasm-bindgen ${bindgenVersion}`) {
  const problem =
    bindgen.error?.code === 'ENOENT'
      ? 'not found'
      : installedVersion || bindgen.error?.message || bindgen.stderr?.trim() || 'unknown version';
  missingTool(
    `wasm-bindgen CLI ${bindgenVersion} is required on PATH (${problem}).`,
    `cargo install wasm-bindgen-cli --version ${bindgenVersion} --locked --force`
  );
}

execFileSync('cargo', ['build', '--locked', '--release', '--target', target, '-p', schemaPackage], {
  stdio: 'inherit',
});

const wasm = join(targetDirectory, target, 'release', 'quent_schema_wasm.wasm');
execFileSync('wasm-bindgen', [wasm, '--target', 'web', '--out-dir', 'dist'], { stdio: 'inherit' });
