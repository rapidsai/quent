<!-- SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved. -->
<!-- SPDX-License-Identifier: Apache-2.0 -->

# Quent evidence deep links

Use these patterns when an analysis report needs links that open directly on
useful evidence. Obtain IDs and time bounds from MCP or CLI evidence first; do
not guess them from labels.

## Required evidence

Before creating a task-focused link, resolve:

- The viewer base URL for the run, without `/api` or `/mcp`.
- Engine and query IDs for that viewer.
- Physical operator or pipeline IDs.
- Exact task/entity and executor resource IDs.
- The complete resource path from engine to the executor.
- The task's state-transition bounds and a small context window.

Viewer links work only while the corresponding `quent-open` viewer is running.
Never include credentials or credential-bearing URLs.

## Link bundle

For each decisive slow query, create:

1. An Entities link with the longest relevant task selected.
2. An Operators link with the implicated physical operators selected.
3. A broad Timeline link showing synchronization across relevant resources.
4. An exact-task Timeline link with the task selected and detail drawer
   restored.
5. A matched normal same-run Timeline link using equivalent presentation state.
6. Matched baseline Operators and Timeline links when available.

The broad timeline answers whether resources stall together. The exact-task
timeline exposes one entity's state transitions. The normal same-run link
controls for code, environment, and telemetry vocabulary; the baseline is an
additional control.

Add a one-sentence `Look for:` blurb to every link. Name the expected visual
signal, not the conclusion the reader should accept.

## Operators view

For CLI-backed operator evidence, pass the matching viewer URL with `--base`:

```sh
pixi run quent operator-facts \
  --api-base "$VIEWER/api" \
  --engine "$ENGINE_ID" \
  --query "$QUERY_ID" \
  --operator "$OPERATOR_IDS" \
  --base "$VIEWER" \
  --non-interactive --json
```

Use the returned `deepLink`. For a custom state file, select physical operator
IDs and create an Operators link:

```json
{
  "selection": {
    "operatorNodeIds": ["OPERATOR_ID"]
  }
}
```

`Look for:` should identify the selected pipelines and the structural property,
span expansion, or statistic difference to compare.

## Entities view

Scope the result so the selected task is visible when the link opens:

```json
{
  "selection": {
    "operatorNodeIds": ["OPERATOR_ID"]
  },
  "entities": {
    "entityType": "task",
    "resourceId": "EXECUTOR_RESOURCE_ID",
    "minUsageS": 0.1,
    "window": {
      "start": 0.0,
      "end": 1.0
    },
    "sortDir": "Desc",
    "pageSize": 100,
    "page": 0,
    "selectedEntityId": "TASK_ID"
  }
}
```

Replace the bounds with the evidence interval plus context. `Look for:` should
name the long state, its duration, and the transition that ends it.

## Exact-task Timeline view

Use the Timeline snapshot example in the
[UI deep-link reference](../../../ui/docs/deep-links.md) for the state shape
and synthetic Entities row ID. Expand the full resource path, pin the exact
executor, and open its Entities row. Set the implicated operators, select the
task, and zoom to its transition interval with context.

A global resource filter does not configure each row. Missing per-row
`resourceTypeSelections` or `fsmSelections` can leave timelines blank.

## Slow versus normal

Find a typical hot iteration of the same query in the candidate run. Verify the
match from workload attributes or ordering and query structure, not UUID
proximity.

Create slow and normal links with:

- Corresponding physical operators selected.
- The same resource and FSM types.
- Equivalent resource paths and executors when stable across iterations.
- Expanded Entities disclosure rows when tasks are evidence.
- Corresponding selected tasks when the evidence supports a match.
- Each iteration's complete evidence window; do not force both onto the slow
  iteration's multi-second scale.

Present them together and explicitly invite opening them side by side:

- `Slow iteration: selected long task`
  - `Look for:` the prolonged state and its ending transition.
- `Normal iteration: corresponding task`
  - `Look for:` the same pipeline and executor completing that state normally.

## Generate and verify

Use the [UI deep-link commands](../../../ui/docs/deep-links.md#agent-commands)
to create and decode links. Pass the appropriate `--tab`, the evidence state
file, and the matching viewer URL as `--base`. Never hand-build compressed
state.

Before reporting a link, confirm:

- Route, viewer, engine, query, and tab match the evidence source.
- Operator and task IDs are exact.
- Zoom bounds include the observed transition plus context.
- The exact executor row is pinned.
- Every displayed row has resource and FSM selections.
- `showNestedChartRows` and the synthetic Entities row are present for tasks.
- The selected entity is present in both Entities and exact-task Timeline links.
- The normal link is a verified corresponding iteration, not merely a nearby ID.
