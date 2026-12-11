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
pixi run quent capabilities --non-interactive --json
```

For investigation workflows and evidence-link templates, use the
[Quent query CLI skill](../../.agents/skills/quent-query-cli/SKILL.md).

Do not duplicate analytical CLI commands as MCP tools. Keep MCP aligned with
the REST surface and the CLI aligned with its typed command catalog.
