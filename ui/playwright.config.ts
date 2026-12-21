// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { defineConfig, devices } from '@playwright/test';

const baseURL = process.env.PLAYWRIGHT_BASE_URL ?? 'http://127.0.0.1:5173';
const apiTarget = process.env.PLAYWRIGHT_API_BASE_URL ?? 'http://127.0.0.1:18080';
const previewCommand = 'pnpm preview --host 127.0.0.1 --port 5173 --strictPort';
const isCI = !!process.env.CI;

export default defineConfig({
  testDir: './e2e',
  testIgnore: '**/demo-gif.spec.ts',
  globalSetup: './e2e/global-setup.ts',
  fullyParallel: true,
  forbidOnly: isCI,
  retries: isCI ? 2 : 0,
  workers: isCI ? 1 : undefined,
  reporter: isCI ? [['list'], ['html', { open: 'never' }]] : [['list']],
  use: {
    baseURL,
    screenshot: isCI ? 'only-on-failure' : 'off',
    trace: 'on-first-retry',
  },
  webServer: process.env.PLAYWRIGHT_BASE_URL
    ? undefined
    : {
        command:
          process.env.PLAYWRIGHT_SKIP_BUILD === '1'
            ? previewCommand
            : `pnpm build && ${previewCommand}`,
        env: {
          ...process.env,
          VITE_API_TARGET: apiTarget,
        },
        url: baseURL,
        reuseExistingServer: !process.env.CI,
        timeout: 120_000,
      },
  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'] },
    },
  ],
});
