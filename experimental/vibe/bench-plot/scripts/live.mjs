// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { watch } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { readReports, selectLatestReports } from './reports.mjs';

const repositoryRoot = fileURLToPath(new URL('../../../..', import.meta.url));

function reportPath(kind, entry) {
  return `/${kind}/${entry.version}/${encodeURIComponent(entry.name)}`;
}

export function liveReports() {
  return {
    name: 'quent-bench-live-reports',
    configureServer(server) {
      const directory = path.resolve(process.env.QUENT_BENCH_RESULTS ?? path.join(repositoryRoot, 'benchmarks', 'results'));
      let current = {};
      const cache = new Map();
      let pending = Promise.resolve();
      const scan = () => {
        pending = pending.then(async () => {
          const reports = await readReports(directory, (message) => server.config.logger.warn(message), cache);
          current = selectLatestReports(reports);
        }).catch((error) => server.config.logger.error(error.message));
      };
      scan();
      let watcher;
      try {
        watcher = watch(directory, scan);
      } catch (error) {
        if (error.code !== 'ENOENT') throw error;
      }
      const interval = setInterval(scan, 5000);
      server.httpServer?.on('close', () => {
        watcher?.close();
        clearInterval(interval);
      });
      server.middlewares.use('/api/selection', async (_req, res) => {
        await pending;
        res.setHeader('Content-Type', 'application/json');
        res.setHeader('Cache-Control', 'no-store');
        const selection = {};
        for (const [kind, entry] of Object.entries(current)) {
          selection[kind] = { url: `/api/report${reportPath(kind, entry)}`, version: entry.version };
        }
        res.end(JSON.stringify(selection));
      });
      server.middlewares.use('/api/report', async (req, res) => {
        await pending;
        const selected = Object.entries(current).find(([kind, entry]) => reportPath(kind, entry) === req.url);
        if (!selected) {
          res.statusCode = 404;
          res.end('Report not found');
          return;
        }
        const [, entry] = selected;
        res.setHeader('Content-Type', 'application/json');
        res.setHeader('Content-Disposition', 'attachment; filename="quent-bench-report.json"');
        res.setHeader('Cache-Control', 'no-store');
        res.end(JSON.stringify(entry.report));
      });
    },
  };
}
