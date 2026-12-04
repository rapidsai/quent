<!-- SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved. -->
<!-- SPDX-License-Identifier: Apache-2.0 -->

# Question CLI

Experimental Quent CLI for discovering query-engine captures and answering
deterministic questions from one query bundle.

This project has the unstable, agent-authored status described by the parent
[`vibe`](../README.md) directory.

## Setup

From the repository root:

```sh
pixi run pnpm --dir experimental/vibe/quent-cli install
```

## Usage

List available commands:

```sh
pixi run quent --help
```

The repository-level `quent` Pixi task runs this package's `ask` command.
Arguments after `quent` are forwarded to the CLI.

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

Pass explicit IDs with `--non-interactive --json` for automation:

```sh
pixi run quent engines \
  --non-interactive --json
pixi run quent queries \
  --engine ENGINE_ID --non-interactive --json
```

Question commands use the same interactive query selector when engine or query
IDs are omitted:

```sh
pixi run quent query-lifecycle
pixi run quent query-structure
pixi run quent operator-facts
pixi run quent operator-statistics-summary
```

`--json` alone does not disable all prompts. `--non-interactive` disables
prompts and returns a typed error when a selection is missing.

Compare one baseline query with one or more candidates:

```sh
pixi run quent query-diff
```

See [Query diff CLI](./query-diff-cli.md) for the detailed comparison contract.

Rank a complete baseline/candidate capture before selecting individual queries:

```sh
pixi run quent regression-rank \
  --baseline-source BASELINE --baseline-engine BASELINE_ENGINE \
  --candidate-source CANDIDATE --candidate-engine CANDIDATE_ENGINE \
  --alignment sequence --executions-per-query 4 --warmup-count 1 \
  --class hot --json
```

`resources`, `entities`, `single-timeline`, and `bulk-timelines` expose the raw
resource/entity/timeline evidence needed after ranking. Their JSON responses
preserve the exact REST request and response; targeted entity/timeline commands
also return an absolute viewer deep link.

## Database sources

Every command accepts database runs as query sources. Repeat `--db-run`, or use
`--db` to enter run IDs interactively:

The two API options serve different systems:

- `--db-api-base-url` selects the Benchmarking API that resolves `--db-run`
  (`QUENT_OPEN_API_BASE_URL` is the environment equivalent).
- `--api-base` selects an already-running local Quent REST API
  (`QUENT_API_BASE_URL` is the environment equivalent). It does not configure
  database-run lookup.

```sh
pixi run quent engines \
  --db-run RUN_ID \
  --db-api-base-url https://benchmark.example.test
pixi run quent query-lifecycle \
  --db-run RUN_ID \
  --db-api-base-url https://benchmark.example.test
```

Runs can be mixed freely with each other and with a local API:

```sh
pixi run quent engines \
  --api-base http://localhost:8080/api \
  --db-api-base-url https://benchmark.example.test \
  --db-run BASELINE_RUN \
  --db-run CANDIDATE_RUN
```

`--db-token`, `--db-trust`, and `--db-trust-all` are also passed to the
temporary `quent-open` viewers. When several sources are available,
single-source commands prompt for one; pass `--source SOURCE_ID` to choose it
explicitly. Use the `sourceId` from `engines` JSON output: the ID is the run ID
for a single-viewer run and looks like `RUN_ID#viewer-slug` for a multi-viewer
run. `engines` lists every source unless `--source` limits it.

Database mode excludes the implicit localhost API. Pass `--api-base` or set
`QUENT_API_BASE_URL` to include a local API alongside database runs.

After an interactive database command finishes, the CLI prompts for another
command. All commands in that session reuse the same `quent-open` viewers;
select `Exit` when finished. JSON and non-interactive invocations remain
one-shot.

### Agent and JSON usage

Prefer environment variables for database credentials, discover source and
engine IDs, then pass all selections explicitly:

```sh
export QUENT_OPEN_API_BASE_URL=https://benchmark.example.test
export QUENT_OPEN_TOKEN=...

pixi run quent engines \
  --db-run RUN_ID --non-interactive --json
pixi run quent query-lifecycle \
  --db-run RUN_ID --source SOURCE_ID --engine ENGINE_ID --query QUERY_ID \
  --non-interactive --json
```

Database-mode JSON output includes source IDs and labels. `query-diff` uses
`--baseline-source` and `--candidate-source` because each selected query may
come from a different local or database source.

Agents can keep the same viewers running with JSON session mode. Send one
request per line; each response is one compact JSON line in the same order. Use
the `sourceId` from `engines` for subsequent requests. The example below assumes
`SOURCE_ID` and `ENGINE_ID` have already been discovered.

```sh
printf '%s\n' \
  '{"command":"engines"}' \
  '{"command":"queries","args":["--source","SOURCE_ID","--engine","ENGINE_ID"]}' \
  '{"command":"query-structure","args":["--source","SOURCE_ID","--engine","ENGINE_ID","--query","QUERY_ID"]}' \
  '{"command":"exit"}' |
  pixi run quent session \
    --db-run RUN_ID --non-interactive --json
```

Each request receives `--json` automatically. Request errors are returned as
machine-error objects without ending the session. Closing stdin or sending the
`exit` command stops every `quent-open` viewer. Add `--linger` to keep viewers
and generated deep links available after EOF until SIGINT/SIGTERM; an explicit
`exit` still stops immediately.

Exact-task links include selected-entity state. Restoring that task and its
detail drawer depends on the separate selected-entity UI deep-link change; it is
intentionally not included in this CLI branch.

See the
[Quent query CLI skill](../../../.agents/skills/quent-query-cli/SKILL.md) for
regression investigation workflows and deep-link templates.

## Validation

```sh
pixi run pnpm --dir experimental/vibe/quent-cli check
```

`artifacts:check` is the part of `check` that compares the generated command
catalogs in `README.md` and `AGENTS.md` with the live command registry and exit
codes. To refresh the catalogs after changing the CLI contract, run:

```sh
pixi run pnpm --dir experimental/vibe/quent-cli artifacts:generate
```
