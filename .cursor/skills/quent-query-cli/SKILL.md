---
name: quent-query-cli
description:
  Discovers and analyzes Quent query-engine captures with MCP and the
  experimental Question CLI, including local APIs, benchmark database runs,
  query structure, lifecycle, operator facts, statistics, timelines, and query
  diffs. Produces visual evidence, actionable Quent deep links, and matched
  slow/normal comparisons. Use when an agent needs deterministic query evidence,
  capture comparison, regression analysis, or machine-readable Quent analysis.
---

<!-- SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved. -->
<!-- SPDX-License-Identifier: Apache-2.0 -->

# Quent Query CLI

Use the CLI from the repository root. Run project tools through Pixi:

```sh
pixi run quent <command> ... --non-interactive --json
```

Use `--non-interactive` and `--json` for agent calls. Pass every selection
explicitly; `--json` alone does not prevent prompts. The Pixi task suppresses
pnpm lifecycle output.

<!-- BEGIN GENERATED: QUENT-CLI-CATALOG -->

## Generated CLI catalog

Global automation flag: `--non-interactive`. Machine output schema:
`schemas/machine-output.schema.json`. Sensitive options are omitted.

| Command                       | Purpose                                                                                                           | Arguments/options                                                                                                                                                                                                                                                                                                                                            | Output schema                                |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------- |
| `engines`                     | Lists engines available from local or database-backed Quent APIs.                                                 | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--source`, `--json`                                                                                                                                                                                                                                                | `schemas/discovery-output.schema.json`       |
| `queries`                     | Lists queries for an engine from a local or database-backed Quent API.                                            | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--engine`, `--source`<br>`--json`                                                                                                                                                                                                                                  | `schemas/discovery-output.schema.json`       |
| `regression-rank`             | Aligns and ranks query regressions across two complete captures.                                                  | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--baseline-source`, `--candidate-source`<br>`--baseline-engine`, `--candidate-engine`, `--alignment`, `--align-key`<br>`--executions-per-query`, `--warmup-count`, `--class`, `--top`<br>`--json`                                                                  | `schemas/regression-rank-output.schema.json` |
| `resources`                   | Lists a query resource hierarchy, types, and stable parent paths.                                                 | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--source`, `--engine`<br>`--query`, `--json`                                                                                                                                                                                                                       | `schemas/raw-evidence-output.schema.json`    |
| `entities`                    | Lists exact query entities and state transitions for a bounded evidence window.                                   | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--source`, `--engine`<br>`--query`, `--start`, `--end`, `--resource`<br>`--resource-group`, `--resource-type`, `--fsm-type`, `--operator`<br>`--min-usage`, `--page`, `--page-size`, `--request-file`<br>`--select-first`, `--base`, `--selected-entity`, `--json` | `schemas/raw-evidence-output.schema.json`    |
| `single-timeline`             | Fetches a targeted resource or resource-group timeline.                                                           | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--source`, `--engine`<br>`--query`, `--start`, `--end`, `--resource`<br>`--resource-group`, `--resource-type`, `--fsm-type`, `--operator`<br>`--bins`, `--long-entity-threshold`, `--request-file`, `--base`<br>`--selected-entity`, `--json`                      | `schemas/raw-evidence-output.schema.json`    |
| `bulk-timelines`              | Fetches comparable timelines for multiple resources or resource groups.                                           | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--source`, `--engine`<br>`--query`, `--start`, `--end`, `--resource`<br>`--resource-group`, `--resource-type`, `--fsm-type`, `--operator`<br>`--bins`, `--long-entity-threshold`, `--request-file`, `--base`<br>`--selected-entity`, `--json`                      | `schemas/raw-evidence-output.schema.json`    |
| `query-lifecycle`             | Reports declared query-relative lifecycle offsets and deterministic intervals from one query bundle.              | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--engine`, `--query`<br>`--source`, `--base`, `--json`                                                                                                                                                                                                             | `schemas/analysis-output.schema.json`        |
| `query-structure`             | Projects plans, workers, operators, ports, and edges into a stable query topology with a structural fingerprint.  | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--engine`, `--query`<br>`--source`, `--base`, `--json`                                                                                                                                                                                                             | `schemas/analysis-output.schema.json`        |
| `operator-facts`              | Returns declared identity, plan, lineage, activity, attributes, statistics, and ports for operator instances.     | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--engine`, `--query`<br>`--source`, `--operator`, `--base`, `--json`                                                                                                                                                                                               | `schemas/analysis-output.schema.json`        |
| `operator-statistics-summary` | Aggregates numeric operator-statistic leaves by logical or physical operator type, structured path, and quantity. | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--engine`, `--query`<br>`--source`, `--base`, `--json`                                                                                                                                                                                                             | `schemas/analysis-output.schema.json`        |
| `query-diff`                  | Compares numeric operator statistics and active spans from two query bundles.                                     | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--engine`, `--baseline-engine`<br>`--baseline-query`, `--baseline-source`, `--candidate`, `--candidate-engine`<br>`--candidate-query`, `--candidate-source`, `--metric`, `--combined-table`<br>`--json`                                                            | `schemas/query-diff-output.schema.json`      |
| `capabilities`                | Describes commands, options, schemas, prompting, and exit codes.                                                  | `--json`                                                                                                                                                                                                                                                                                                                                                     | `schemas/capabilities-output.schema.json`    |
| `doctor`                      | Checks CLI runtime, workspace, credentials, and API connectivity.                                                 | `--api-base`, `--db-run`, `--db-api-base-url`, `--json`                                                                                                                                                                                                                                                                                                      | `schemas/doctor-output.schema.json`          |
| `session`                     | Runs multiple JSON commands with shared query sources.                                                            | `--api-base`, `--db`, `--db-run`, `--db-api-base-url`<br>`--db-trust`, `--db-trust-all`, `--json`, `--linger`                                                                                                                                                                                                                                                | `schemas/machine-output.schema.json`         |

Exit codes: `0` success, `1` internal, `2` usage, `3` missing_selection, `4`
trust_auth, `5` connectivity; signals retain `130` and `143`.
<!-- END GENERATED: QUENT-CLI-CATALOG -->

## Choose query sources

- Local only: omit database options. The API defaults to `QUENT_API_BASE_URL` or
  `http://localhost:8080/api`.
- Database only: pass one or more `--db-run RUN_ID` values. Set
  `QUENT_OPEN_API_BASE_URL` and `QUENT_OPEN_TOKEN` in the environment.
- Local plus database: combine `--api-base LOCAL_QUENT_API` with `--db-run`.
- Never pass the Benchmarking API to `--api-base`; use `--db-api-base-url` or
  `QUENT_OPEN_API_BASE_URL`.
- Prefer credential environment variables over command arguments or logs.
- If `quent-open` requires trust in non-interactive use, pass the narrowest
  suitable `--db-trust REMOTE`; use `--db-trust-all` only when justified.

Database mode excludes the implicit local API. When multiple sources exist, pass
`--source` to single-query commands. For `query-diff`, pass `--baseline-source`
and `--candidate-source`.

## Discover IDs before analysis

List engines:

```sh
pixi run quent engines \
  [SOURCE_OPTIONS] --json
```

Read source IDs and engine IDs from `.data`. Then list queries:

```sh
pixi run quent queries \
  [SOURCE_OPTIONS] --source SOURCE_ID --engine ENGINE_ID --json
```

Do not guess IDs from labels. In local-only mode, omit `--source` unless an
explicit source is present in the discovery result. Preserve each `appBaseUrl`
for links and `initial_group_by_attribute` for deterministic attribute
alignment.

## Choose the analysis command

- `query-lifecycle`: declared query-relative lifecycle offsets and intervals.
- `query-structure`: plans, workers, operators, ports, edges, integrity checks,
  and a structural fingerprint.
- `operator-facts`: operator identity, lineage, activity, attributes,
  statistics, and ports. Add `--operator ID[,ID...]` to narrow the result.
- `operator-statistics-summary`: numeric statistic aggregates by plan scope,
  operator type, structured path, and quantity.
- `query-diff`: baseline-to-candidate changes in numeric operator statistics and
  active spans.
- `regression-rank`: align complete query catalogs by attributes or recorded
  execution sequence, split warmup/hot executions, and rank regression share.
- `resources`: flatten resource ancestry and discover exact resource, group,
  resource-type, and FSM-type IDs.
- `entities`: retrieve paged exact state transitions and generate a scoped
  Entities link.
- `single-timeline` / `bulk-timelines`: retrieve targeted timeline evidence and
  generate detailed Timeline links.

Run a single-query command with explicit selections:

```sh
pixi run quent COMMAND \
  [SOURCE_OPTIONS] --source SOURCE_ID --engine ENGINE_ID --query QUERY_ID --json
```

For local-only analysis, omit `--source`. Treat the result's evidence,
resolution, integrity findings, and limitations as part of the answer; do not
present derived values as direct measurements.

## Compare queries

Discover all source, engine, and query IDs first. Then run:

```sh
pixi run quent query-diff \
  [SOURCE_OPTIONS] \
  --baseline-source SOURCE_ID \
  --baseline-engine ENGINE_ID \
  --baseline-query QUERY_ID \
  --candidate-source SOURCE_ID \
  --candidate-engine ENGINE_ID \
  --candidate-query QUERY_ID \
  --metric all \
  --json
```

Repeat candidate options for multiple candidates. Candidate source values map to
all `--candidate ENGINE:QUERY` entries first, then all `--candidate-query`
entries. Prefer fully explicit engine and source options.

Do not add logical and physical summaries together; they are overlapping views.
`active_span_s` can include idle gaps and is not CPU or GPU execution time.

## Investigate regressions with CLI or MCP

The complete workflow works through the CLI alone. Prefer it for database runs
because one session can own multiple temporary viewers, rank complete catalogs,
fetch raw entities/timelines, and emit links without configuring one MCP server
per run. MCP remains an optional interactive source of the same raw evidence.
Present raw responses as observed facts and ranking/diff calculations as derived
evidence.

For a baseline and candidate:

1. Discover source, engine, and query IDs; never infer IDs from labels.
2. Run `regression-rank`. Use attribute alignment when both catalogs expose the
   same grouping hint; otherwise use sequence alignment with explicit
   `--executions-per-query` and `--warmup-count`. Never align by UUID proximity.
3. Rank the requested class (`--class hot` for hot iterations) and inspect every
   unmatched record before trusting totals.
4. Inspect leading queries with `query-structure`, `query-lifecycle`,
   `operator-statistics-summary`, and `query-diff`.
5. Use `resources`, then targeted `entities`, `single-timeline`, or
   `bulk-timelines` only for operators/resources implicated by earlier evidence.
6. Classify the result as structural change, work amplification, tail latency,
   or insufficient evidence.

Treat user-supplied query numbers as hypotheses, not a scope restriction. Never
reuse query, operator, resource, or task IDs from another capture or example.

For a complete nightly with repeated executions in recorded query order:

```sh
pixi run quent regression-rank \
  [SOURCE_OPTIONS] \
  --baseline-source BASELINE_RUN --baseline-engine BASELINE_ENGINE \
  --candidate-source CANDIDATE_RUN --candidate-engine CANDIDATE_ENGINE \
  --alignment sequence --executions-per-query 4 --warmup-count 1 \
  --class hot --non-interactive --json
```

Use each ranked group's `executions` to select the slow iteration and a typical
same-run hot control. The catalog `completed_s` offset is query-relative
telemetry, not external benchmark wall time.

Report an executive conclusion, comparability checks, ranked regressions,
structural/lifecycle/operator evidence, confidence, limitations, and the next
investigation. Distinguish facts from interpretation. Preserve evidence,
resolution, integrity, and limitation fields, and never print tokens or
credential-bearing URLs.

## Build a useful evidence report

Do not return only prose. Produce a persistent report or canvas when supported,
with compact tables or charts at each analytical stage:

1. Benchmark and environment comparability.
2. Source, engine, and query alignment.
3. Ranked per-query regressions.
4. Per-iteration distributions for leading queries.
5. Structure and lifecycle comparisons.
6. Largest operator active-span or statistic changes.
7. Targeted task-state evidence for localized stalls.

For each leading query, provide actionable links to the available Quent views:

- **Entities:** select the decisive task and scope the result to its operator,
  exact resource, and evidence window.
- **Operators:** select the implicated physical operators or pipelines.
- **Timeline:** include both a broad cross-resource view and an exact-task view.
  Configure every displayed row with a resource type and FSM type. When an
  entity is evidence, expand its synthetic Entities disclosure row and restore
  the selected entity.

Every link needs a one-sentence `Look for:` blurb naming the expected visual
signal. Pair anomalously slow iterations with a verified normal iteration of the
same query from the same run, using equivalent presentation state so they can be
opened side by side. Add the matched baseline as another control when available.

Read [deep-links.md](deep-links.md) before generating evidence links. Follow its
state templates and decode checklist; never create compressed `s=v3...` payloads
manually.

Treat a long `preparing`, waiting, or similar state as the observed location of
delay, not proof of the responsible subsystem. Likewise, `active_span_s`
includes idle gaps and is not execution time.

Use these classifications consistently:

- **Structural change:** topology, operator composition, or fingerprint changed.
- **Work amplification:** comparable structure performs more measurable work.
- **Tail latency:** typical/best behavior remains close, but isolated iterations
  stall.
- **Insufficient evidence:** available telemetry cannot support the attribution.

## Reuse database viewers

For multiple calls over the same database runs, use a JSON Lines session so the
temporary viewers are built once:

```sh
printf '%s\n' \
  '{"command":"engines"}' \
  '{"command":"queries","args":["--source","RUN_ID","--engine","ENGINE_ID"]}' \
  '{"command":"query-structure","args":["--source","RUN_ID","--engine","ENGINE_ID","--query","QUERY_ID"]}' |
  pixi run quent session \
    --db-run RUN_ID --json --linger
```

Each non-empty input line receives one compact JSON response in order. The
session adds `--json` automatically, returns request errors without exiting, and
stops viewers on `exit`. Without `--linger`, EOF also stops viewers; with
`--linger`, EOF keeps database-backed links usable until SIGINT/SIGTERM. Use
explicit `--db-run`; session mode does not accept an interactive `--db`
selection.

Selected-entity restoration in exact-task Timeline links requires the separate
selected-entity UI deep-link change. The CLI still emits the complete state so
links begin working when that UI change is present; this branch does not include
the UI implementation.

## Interpret machine output

Successful output uses:

```json
{ "schemaVersion": 3, "command": "COMMAND", "data": {} }
```

One-shot failures write a versioned error envelope to stderr and exit nonzero.
Session failures return an error object as the response line and continue. Check
`schemaVersion` before relying on fields and retain the command's evidence and
limitation metadata in any summary.

## Validate CLI changes

After changing the CLI or this workflow, run:

```sh
pixi run pnpm --dir experimental/vibe/quent-cli check
```
