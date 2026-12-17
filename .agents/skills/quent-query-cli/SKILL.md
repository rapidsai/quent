---
name: quent-query-cli
description: Discovers and analyzes Quent query-engine captures with MCP and the
  experimental Question CLI, including local APIs, benchmark database runs,
  query structure, lifecycle, operator facts, statistics, timelines, and query
  diffs. Use for deterministic query evidence, capture comparison, regression
  analysis, or actionable Quent deep links.
---

<!-- SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved. -->
<!-- SPDX-License-Identifier: Apache-2.0 -->

# Quent Query CLI

Run commands through Pixi from the repository root. For the command catalog,
output schemas, and exit codes, see the
[CLI README](../../../experimental/vibe/quent-cli/README.md#generated-cli-catalog)
or ask the CLI directly:

```sh
pixi run quent capabilities --non-interactive --json
```

Use `--non-interactive --json` for agent calls and pass every selection
explicitly. JSON output alone does not prevent prompts.

## Choose query sources

- Local only: omit database options. The REST API defaults to
  `QUENT_API_BASE_URL` or `http://localhost:8080/api`.
- Database only: pass one or more `--db-run RUN_ID` values. Set
  `QUENT_OPEN_API_BASE_URL` and `QUENT_OPEN_TOKEN` in the environment.
- Local plus database: combine `--api-base LOCAL_QUENT_API` with `--db-run`.
- Never pass the Benchmarking API to `--api-base`; use `--db-api-base-url` or
  `QUENT_OPEN_API_BASE_URL`.
- If `quent-open` requires trust, use the narrowest suitable
  `--db-trust REMOTE`.

Database mode excludes the implicit local API. When multiple sources exist,
pass `--source` to single-query commands. For `query-diff`, pass
`--baseline-source` and `--candidate-source`.

## Discover IDs before analysis

List engines:

```sh
pixi run quent engines \
  [SOURCE_OPTIONS] --non-interactive --json
```

Read engine IDs and database `sourceId` values from `.data`. A multi-viewer run
returns IDs such as `RUN_ID#viewer-slug`, not the bare run ID. Then list
queries:

```sh
pixi run quent queries \
  [SOURCE_OPTIONS] --source SOURCE_ID --engine ENGINE_ID --non-interactive --json
```

Do not guess IDs from labels. In local-only mode, omit `--source`.

## Choose the analysis command

- `query-lifecycle`: declared query-relative lifecycle offsets and intervals.
- `query-structure`: plans, workers, operators, ports, edges, integrity checks,
  and a structural fingerprint.
- `operator-facts`: operator identity, lineage, activity, attributes,
  statistics, and ports. Add `--operator ID[,ID...]` to narrow the result.
- `operator-statistics-summary`: numeric statistic aggregates by plan scope,
  operator type, structured path, and quantity.
- `query-diff`: baseline-to-candidate changes in numeric operator statistics
  and active spans.

```sh
pixi run quent COMMAND \
  [SOURCE_OPTIONS] --source SOURCE_ID --engine ENGINE_ID --query QUERY_ID \
  --non-interactive --json
```

Treat the result's evidence, resolution, integrity findings, and limitations as
part of the answer. Do not present derived values as direct measurements.

## Compare queries

```sh
pixi run quent query-diff \
  [SOURCE_OPTIONS] \
  --baseline-source BASELINE_SOURCE_ID \
  --baseline-engine BASELINE_ENGINE_ID \
  --baseline-query BASELINE_QUERY_ID \
  --candidate-source CANDIDATE_SOURCE_ID \
  --candidate CANDIDATE_ENGINE_ID:CANDIDATE_QUERY_ID \
  --metric all \
  --non-interactive --json
```

Repeat candidate options for multiple candidates. Repeated candidate source
values map to all `--candidate ENGINE:QUERY` entries first, then all
`--candidate-query` entries. Do not add logical and physical summaries
together; they overlap. `active_span_s` can include idle gaps and is not CPU or
GPU execution time.

## Investigate regressions with MCP and CLI

Use MCP for raw discovery, query bundles, entities, and targeted timelines. Use
the CLI for deterministic lifecycle, structure, statistics, and diff
calculations. Distinguish observed facts from derived evidence.

Prefer database-backed CLI discovery for broad multi-run ranking. Start
per-run MCP viewers only for queries that need raw timeline or entity
evidence. Track run, source, and viewer separately; each MCP server and deep
link belongs to one viewer.

1. Discover source, engine, and query IDs; never infer IDs from labels.
2. Align equivalent queries by workload and custom attributes, not UUID.
3. Rank comparable changes using only metrics available in both runs.
4. Inspect leading queries with `query-structure`, `query-lifecycle`,
   `operator-statistics-summary`, and `query-diff`.
5. Request MCP timelines only for operators or resources implicated by earlier
   evidence.
6. Classify results as structural change, work amplification, tail latency, or
   insufficient evidence.

Treat user-supplied query numbers as hypotheses unless the user defines them as
the scope. Never reuse query, operator, resource, or task IDs from another
capture. Treat long `preparing` or waiting states as the observed location of
delay, not proof of the responsible subsystem.

## Report evidence

Summarize the conclusion, comparability, leading regressions, evidence,
confidence, limitations, and next investigation. Use compact tables or charts
for query ranking, iteration distributions, structure and lifecycle
comparisons, and targeted operator or task evidence where useful.

For leading queries, link to the relevant Entities, Operators, and Timeline
views. Pair anomalously slow iterations with a verified normal iteration of
the same query and run, using equivalent presentation state. Include a matched
baseline control when available. Give each link a one-sentence `Look for:`
blurb naming the expected visual signal.

Follow [the deep-link templates and verification checklist](deep-links.md).
Never hand-build compressed `s=v3...` payloads or print tokens or
credential-bearing URLs.

## Reuse database viewers

Use a JSON Lines session to build temporary viewers once. Send one request at
a time, starting with `engines`. Use its `sourceId` and engine ID in subsequent
requests, and use the query ID returned by `queries` for `query-structure`.

```sh
pixi run quent session --db-run RUN_ID --non-interactive --json
```

```jsonl
{"command":"engines"}
{"command":"queries","args":["--source","SOURCE_ID","--engine","ENGINE_ID"]}
{"command":"query-structure","args":["--source","SOURCE_ID","--engine","ENGINE_ID","--query","QUERY_ID"]}
{"command":"exit"}
```

Each request receives `--json` automatically. The session returns compact
responses in order, reports individual request errors without exiting, and stops
viewers on `exit` or EOF. Pass `--db-run` explicitly; session mode does not
accept the interactive `--db` prompt.

With `--json`, one-shot command errors (such as invalid options) write a
versioned JSON error envelope to stderr and exit nonzero. Failed checks in
`doctor --json` are reported differently: the completed report goes to stdout
with `data.healthy: false` and a nonzero exit status. Doctor does not write an
error envelope to stderr for failed checks.

Session errors are response lines. Check `schemaVersion` before relying on
fields and preserve evidence, resolution, and limitation metadata in summaries.
