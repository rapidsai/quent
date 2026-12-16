<!-- rumdl-disable MD033 MD041 -->

<h1 align="center">
  <img src="ui/public/logo.svg" alt="Quent honey badger logo" width="72" align="absmiddle">
  Quent
</h1>

<p align="center">
  <a href="https://github.com/rapidsai/quent/actions/workflows/rust.yml"><img src="https://github.com/rapidsai/quent/actions/workflows/rust.yml/badge.svg" alt="Rust CI"></a>
  <a href="https://github.com/rapidsai/quent/actions/workflows/python.yml"><img src="https://github.com/rapidsai/quent/actions/workflows/python.yml/badge.svg" alt="Python CI"></a>
  <a href="https://github.com/rapidsai/quent/actions/workflows/cpp.yml"><img src="https://github.com/rapidsai/quent/actions/workflows/cpp.yml/badge.svg" alt="C++ CI"></a>
  <a href="https://github.com/rapidsai/quent/actions/workflows/ui.yml"><img src="https://github.com/rapidsai/quent/actions/workflows/ui.yml/badge.svg" alt="UI CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/rapidsai/quent" alt="Apache-2.0 license"></a>
</p>

<p align="center">
  <a href="https://rapidsai.github.io/quent/simulator/#/profile/engine/01a07b4c-86ab-7971-97c1-24879c41910e/query/01a07b4c-86ab-7971-97c1-28ffb10dde0d/timeline">Try the query engine UI</a>
  &bull;
  <a href="https://rapidsai.github.io/quent/schema/">Schema Explorer</a>
  &bull;
  <a href="https://rapidsai.github.io/quent/tutorial/">Tutorial</a>
</p>

<table>
<tr>
<td valign="middle">

Quent helps you build application-specific analysis tools that work at the level
of abstraction you choose.

At its core, Quent generates two libraries from one schema that defines your
application's events and their semantics:

- A type-safe, low-latency instrumentation library that records events.
- A type-safe analysis library for loading recorded events and querying them
  through typed accessors.

The entities and their events you choose to model in your schema are the only
ones you work with when producing or analyzing Quent data. [Semantic
modules](#semantic-modules) let you give those events richer meaning and define
rules that Quent can enforce.

A single definition keeps instrumentation, analysis, and visualization aligned.
In statically typed languages, the compiler will catch mistakes. The
instrumentation API is available in Rust, with experimental bindings for C++ and
Python.

</td>
<td align="center" valign="middle" width="45%">
<img src="docs/figures/overview.svg" alt="Quent schema-driven instrumentation and analysis architecture" width="100%">
</td>
</tr>
</table>

## Example

Suppose your application runs things you call tasks, and you want to
understand why they pause. This [schema](examples/readme/model.yaml) models a
`Task` and defines three events to record at runtime.

```yaml
quent: "0.2.0"
model: readme # Application-specific model name.

# The application defines the entities, events, and attribute types.
entities:
  Task:
    events:
      running:
        multi: true
      paused:
        multi: true
        attributes:
          - reason: string
      finished: {}
```

The generated instrumentation API can record events for your task:

```rust
// The observer provides handles for task instances.
let mut task = context.observer::<Task>().handle();

task.running()?;
// Application-specific work goes here.
task.paused("no input")?;
task.running()?;
task.finished()?;
```

The analysis API generated from the same schema reads the exported events
through typed accessors.

```rust
for task in store.entities::<Task>()? {
    println!("Task: {}", task.id().uuid());
    println!("Times run: {}", task.running().count());
    for pause in task.paused() {
        println!("Paused: {}", pause.reason());
    }
    if let Some(finished) = task.finished() {
        let timestamp = finished.timestamp();
        println!("Finished: {timestamp}");
    } else {
        println!("Never finished");
    }
}

// Example output. The timestamp is in nanoseconds since the Unix epoch.
// Task: 01a27936-0a5e-7ac1-a204-660d63848d96
// Times run: 2
// Paused: no input
// Finished: 1797329914462864583
```

## Semantic Modules

Recording named events with type-safe fields might resemble structured logging,
but Quent goes beyond that through the concept of _semantic modules_. These are
opt-in, composable, well-curated vertical slices of the performance analysis
stack. They can add rules about events, shape the instrumentation API, influence
how events are exported and analyzed, and provide UI, CLI, or MCP components.

For example, the finite-state machine module lets you declare that an entity's
events represent state transitions. The machine defines which transitions are
valid from each state. The module augments three layers of the stack:

1. It adds YAML keys such as `fsms`, `initial`, and `to` for declaring
   an FSM.

   ```yaml
   fsms:
     TaskFsm:
       states:
         running:
           initial: true
           to: [paused, finished]
         paused:
           attributes:
             - reason: string
           to: [running]
         finished: {}
   ```

2. It provides a specialized handle in the generated instrumentation API.
   Each transition returns a handle whose type represents the next state.
   This typestate pattern lets the compiler reject invalid transitions.

   ```rust
   let task = context.observer::<TaskFsm>().handle(); // FsmHandle<TaskFsm>
   let running = task.running(); // FsmHandle<TaskFsm, Running>
   let paused = running.paused("no input"); // FsmHandle<TaskFsm, Paused>
   let running = paused.running();
   let _finished = running.finished(); // FsmHandle<TaskFsm, Finished>
   // Finished is a terminal state.
   ```

3. It lets the analysis API interpret recorded events as transitions. The time
   between consecutive transitions gives the duration of the state they enclose.

   ```rust
   for task in store.entities::<TaskFsm>()? {
       for state in task.states() {
           println!("{}: {} ns", state.name(), state.span().duration());
       }
   }
   ```

Here is a current list of semantic modules that you can mix and match for your
application:

- [`quent-fsm`](crates/fsm/): models valid event sequences as finite-state
  machines, supporting compile-time transition checks and analysis-time
  validation.
- [`quent-resource`](crates/resource/): models resources such as memories,
  channels, and processing elements, and their usage by entities. Supports
  utilization timelines and checks for saturation above a threshold for a
  specified duration.
- [`quent-log`](crates/log/): defines entity-scoped logging sinks with ordered
  severity levels and arbitrary event attributes.
- [`quent-metric`](crates/metric/): defines numeric time series from timestamped
  sample events, with an optional unit shared by all samples.
- [`quent-dag`](crates/dag/): defines directed acyclic graphs using entity types
  for graphs, vertices, and edges, with typed references for graph membership
  and edge endpoints.
- [`quent-ref-target`](crates/ref-target/): restricts entity references to a
  specified entity type.
- [`quent-ref-tree`](crates/ref-tree/): defines entity hierarchies that provide
  a canonical path for exploring related events.
- [`quent-os`](crates/os/): identifies entities as operating-system processes
  and threads for correlation with external event streams.

Quent does not currently support third-party semantic module plugins, but this
may become a feature in the future.

## Status

Quent is experimental and in early beta. We allow and encourage making as many
breaking changes now rather than later (after v1.0). For now, it is distributed
as a source-only Git tag. Also see our
[versioning policy](CONTRIBUTING.md#versioning) and
[schema source compatibility](crates/yaml/README.md#compatibility-and-versioning-of-application-event-models-as-yaml-sources).

## Use case

Quent is used in data processing engines such as the GPU-accelerated
[SiriusDB](https://www.sirius-db.com/) and [cuDF
Polars](https://docs.rapids.ai/api/cudf/stable/cudf_polars/). Accelerated and
distributed data-processing engines are the main use case guiding Quent's
development.

Continuous benchmarks of these systems can cover thousands of queries and system
configurations per commit. Developers can leverage application-specific tools
built with Quent to very quickly narrow the scope of performance investigations
in terms of their application's own abstractions. Very often, performance
regressions or improvements can already be explained at that level. If not, they
can then spend more time with a traditional general-purpose profiler for a
closer look.

### Demo

![Quent overview demo](ui/docs/screenshots/demo.gif)

[Try the hosted demo](https://rapidsai.github.io/quent/simulator/#/profile/engine/01a07b4c-86ab-7971-97c1-24879c41910e/query/01a07b4c-86ab-7971-97c1-28ffb10dde0d/timeline)
without installing anything.

The demo uses a simulated query engine's own abstractions for operators, tasks,
and resources, all defined in its Quent schema. The execution plan appears as a
directed acyclic graph. The timeline can be filtered by operator to show its
tasks and the resources they use.

## Language support

Quent generates one canonical Rust instrumentation library. When needed,
additional code generators can provide bindings over that implementation. This
keeps event behavior and exporter integration consistent across languages
without maintaining separate language-specific SDKs. The experimental
generators currently support C++ and Python:

- [`quent-schema-codegen-cpp`](experimental/vibe/codegen/cpp/) generates C++
  bindings with CXX.
- [`quent-schema-codegen-python`](experimental/vibe/codegen/python/) generates
  Python bindings and type stubs with PyO3.

Quent does not generate cross-language bindings for analysis.

## Exporters

- File
  - [NDJSON](crates/io/ndjson/) (newline-delimited JSON)
  - [MessagePack](crates/io/msgpack/)
  - [Postcard](crates/io/postcard/)
- Network
  - [gRPC streaming to a collector](crates/io/collector/)
- [Callback](crates/io/callback/)
- Planned:
  - Parquet file export using [`narrow`](https://github.com/mbrobbel/narrow)

## Integrations

The [NVTX integration](integrations/nvtx/) captures NVTX annotations as Quent
events for analysis and visualization. We plan to let Quent instrumentation also
emit NVTX ranges so they can be viewed in NVIDIA Nsight Systems.

## Tutorial

The [tutorial](https://rapidsai.github.io/quent/tutorial/) explores Quent in
more depth. It walks through schema design, the instrumentation API, and
semantic modules with examples in Rust, C++, and Python.

### Explore the modeling approach

The [Quent Schema Explorer](https://rapidsai.github.io/quent/schema/)
is a browser-based YAML schema editor and visualization tool. Use it to edit
example schemas and explore how Quent models entities, events, finite-state
machines, resources, and their relationships without installing anything.

## More information

- [Complete instrumentation and store examples](examples/)
- [Development guide](DEVELOPMENT.md)
- [Contributing guide](CONTRIBUTING.md)
