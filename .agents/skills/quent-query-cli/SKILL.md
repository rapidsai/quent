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
returns IDs such as `RUN_ID#viewer-slug`, not the bare run ID. Then list queries:

```sh
pixi run quent queries \
  [SOURCE_OPTIONS] --source SOURCE_ID --engine ENGINE_ID --non-interactive --json
```

Do not guess IDs from labels. In local-only mode, omit `--source`. Preserve each
`appBaseUrl` for links and `initial_group_by_attribute` for deterministic
attribute alignment.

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
- `regression-rank`: align complete catalogs by attributes or recorded
  execution sequence, distinguish warmup and hot executions, and rank
  regression share.
- `resources`: inspect resource ancestry and discover valid resource, group,
  resource-type, and FSM-type IDs.
- `entities`: retrieve paged exact state transitions and generate a scoped
  Entities link.
- `single-timeline` / `bulk-timelines`: retrieve targeted timeline evidence
  and generate detailed Timeline links.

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

## Investigate regressions with CLI or MCP

The CLI can rank query catalogs, fetch raw entities and timelines, and build
links across multiple database viewers in one session. MCP is an optional
interactive source of raw evidence. Distinguish observed facts from derived
ranking and diff calculations. Track run, source, and viewer separately; each
deep link belongs to one viewer.

1. Discover source, engine, and query IDs; never infer IDs from labels.
2. Run `regression-rank`. Use attribute alignment when both catalogs expose the
   same grouping hint; otherwise use sequence alignment with explicit
   `--executions-per-query` and `--warmup-count`. Never align by UUID proximity.
3. Rank the requested class (`--class hot` for hot iterations) and inspect
   unmatched records before trusting totals.
4. Inspect leading queries with `query-structure`, `query-lifecycle`,
   `operator-statistics-summary`, and `query-diff`.
5. Use `resources`, then targeted `entities`, `single-timeline`, or
   `bulk-timelines` for operators and resources implicated by earlier evidence.
6. Classify results as structural change, work amplification, tail latency, or
   insufficient evidence.

For a complete nightly with repeated executions in recorded query order:

```sh
pixi run quent regression-rank \
  [SOURCE_OPTIONS] \
  --baseline-source BASELINE_SOURCE_ID --baseline-engine BASELINE_ENGINE_ID \
  --candidate-source CANDIDATE_SOURCE_ID --candidate-engine CANDIDATE_ENGINE_ID \
  --alignment sequence --executions-per-query 4 --warmup-count 1 \
  --class hot --non-interactive --json
```

Use each ranked group's `executions` to select the slow iteration and a typical
same-run hot control. The catalog `completed_s` offset is query-relative
telemetry, not external benchmark wall time.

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
viewers on `exit` or EOF. With `--linger`, EOF keeps database-backed links
usable until interrupted. Pass `--db-run` explicitly; session mode does not
accept the interactive `--db` prompt.

Exact-task Timeline links include the selected-entity state. The viewer must
support selected-entity restoration to highlight the task and open its detail
drawer.

One-shot errors write a versioned JSON envelope to stderr and exit nonzero.
Session errors are response lines. Check `schemaVersion` before relying on
fields and preserve evidence, resolution, and limitation metadata in summaries.
