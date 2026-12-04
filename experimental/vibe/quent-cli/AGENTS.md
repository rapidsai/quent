# Agent instructions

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

## Query sources

Every `pixi run quent` command can use:

- The local Quent API (implicit outside database mode, or explicit with
  `--api-base` / `QUENT_API_BASE_URL`).
- One or more benchmark database runs via repeatable `--db-run`.
- Local and database sources together when `--api-base` and `--db-run` are
  combined.

The endpoint flags are not interchangeable:

- `--db-api-base-url` / `QUENT_OPEN_API_BASE_URL` selects the Benchmarking API
  used to resolve `--db-run` and start temporary `quent-open` viewers.
- `--api-base` / `QUENT_API_BASE_URL` selects an already-running local Quent
  REST API. Never pass the Benchmarking API URL through `--api-base`.
- With `--db-run`, include `--api-base` only when the command intentionally
  needs both the local source and database-run sources.

Use `--source` for commands that operate on one source. `engines` lists all
registered sources by default. For `query-diff`, use `--baseline-source` and
repeatable `--candidate-source` instead.

Use `regression-rank` before selecting individual queries. Follow with
`resources`, `entities`, and targeted timeline commands; these commands can
complete the regression workflow without MCP. Keep database viewers and emitted
links alive after JSON input closes with `session --linger`.

For deterministic agent calls, pass explicit source, engine, query, and metric
IDs with `--non-interactive --json`. Use the `sourceId` from `engines` for
database sources. Prefer `QUENT_OPEN_API_BASE_URL` and `QUENT_OPEN_TOKEN` over
putting credentials in command arguments or logs.

Keep database startup, historical viewer API compatibility, and source cleanup
centralized in `src/querySources.ts`. Validate changes with:

```sh
pixi run pnpm --dir experimental/vibe/quent-cli check
```
