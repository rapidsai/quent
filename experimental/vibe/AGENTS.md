<!-- SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved. -->
<!-- SPDX-License-Identifier: Apache-2.0 -->

# Agent telemetry surfaces

Use `quent-mcp` for raw REST facts: engines, query bundles, entities, and
timelines. Its generated contract is in
[`quent-mcp/tool-manifest.json`](quent-mcp/tool-manifest.json).

Use `quent-cli` for deterministic lifecycle and topology projections, operator
summaries, structural fingerprints, and query comparisons. Discover its
machine contract with:

```sh
pixi run pnpm --silent --dir experimental/vibe/quent-cli ask \
  capabilities --non-interactive --json
```

Do not duplicate analytical CLI commands as MCP tools. Keep MCP aligned with
the REST surface and the CLI aligned with its typed command catalog.
