// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig, lazyPlugins } from 'vite-plus';
import { liveReports } from './scripts/live.mjs';

export default defineConfig({
  fmt: {
    semi: true,
    trailingComma: 'es5',
    singleQuote: true,
    printWidth: 100,
    tabWidth: 2,
    useTabs: false,
    arrowParens: 'avoid',
    endOfLine: 'lf',
    sortPackageJson: false,
    ignorePatterns: ['pnpm-lock.yaml', 'node_modules/', 'dist/'],
  },
  lint: {
    jsPlugins: [{ name: 'vite-plus', specifier: 'vite-plus/oxlint-plugin' }],
    rules: { 'vite-plus/prefer-vite-plus-imports': 'error' },
    env: {
      builtin: true,
      browser: true,
      node: true,
    },
    options: { typeAware: true, typeCheck: true },
  },
  base: './',
  plugins: lazyPlugins(() => [tailwindcss(), svelte(), liveReports()]),
  build: { outDir: 'dist', emptyOutDir: true },
});
