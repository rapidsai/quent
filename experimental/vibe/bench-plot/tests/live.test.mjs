// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import { createServer } from 'vite';

const root = fileURLToPath(new URL('..', import.meta.url));

test('local server follows a new complete report and serves its download', { timeout: 10000 }, async () => {
  const directory = await mkdtemp(path.join(os.tmpdir(), 'quent-bench-live-'));
  const original = process.env.QUENT_BENCH_RESULTS;
  process.env.QUENT_BENCH_RESULTS = directory;
  const fixture = JSON.parse(await readFile(path.join(root, 'tests/fixtures/report.json'), 'utf8'));
  await writeFile(path.join(directory, 'old.json'), JSON.stringify(fixture));
  const server = await createServer({ root, configFile: path.join(root, 'vite.config.ts'),
    server: { host: '127.0.0.1', port: 0 } });
  try {
    await server.listen();
    const address = server.httpServer.address();
    const base = `http://127.0.0.1:${address.port}`;
    const selection = () => fetch(`${base}/api/selection`).then((response) => response.json());
    const initial = await selection();
    assert.match(initial.latency.url, /old\.json/);
    await writeFile(path.join(directory, 'new.json'), '{');
    await new Promise((resolve) => setTimeout(resolve, 150));
    assert.match((await selection()).latency.url, /old\.json/);
    fixture.system.captured_at_unix_seconds += 1;
    await writeFile(path.join(directory, 'new.json'), JSON.stringify(fixture));
    async function waitForSelection(matches) {
      for (let attempt = 0; attempt < 30; attempt++) {
        const latest = await selection();
        if (matches(latest)) return latest;
        await new Promise((resolve) => setTimeout(resolve, 100));
      }
      assert.fail('Timed out waiting for the report selection');
    }
    const latest = await waitForSelection((reports) => reports.latency?.url.includes('new.json'));
    assert.deepEqual(Object.keys(latest), ['latency']);
    const latency = await fetch(base + latest.latency.url);
    assert.deepEqual(await latency.json(), fixture);
    assert.equal((await fetch(base + initial.latency.url)).status, 404);

    const replacement = { system: fixture.system, cases: [{
      implementation: 'quent', exporter: 'postcard', event_shape: 'empty', threads: 1,
      throughput: { events: 20, bursts: [{ elapsed_ns: 1000, bytes: 640 }] },
    }] };
    await writeFile(path.join(directory, 'new.json'), JSON.stringify(replacement));
    const updated = await waitForSelection((reports) => reports.throughput);
    assert.equal((await fetch(base + latest.latency.url)).status, 404);
    const throughput = await fetch(base + updated.throughput.url);
    assert.deepEqual(await throughput.json(), replacement);
    assert.equal(latency.headers.get('content-disposition'), 'attachment; filename="latency.json"');
    assert.equal(throughput.headers.get('content-disposition'), 'attachment; filename="throughput.json"');
  } finally {
    await server.close();
    if (original === undefined) delete process.env.QUENT_BENCH_RESULTS;
    else process.env.QUENT_BENCH_RESULTS = original;
    await rm(directory, { recursive: true, force: true });
  }
});
