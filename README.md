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

Quent helps build dedicated performance analysis tools tailored to your
application in order to reduce the time it takes you to arrive to conclusions
about performance.

You first define a _schema_ of _events_ and their _attributes_ describing the
things you want to observe (called _entities_) at runtime.

Quent then turns the _schema_ into a dedicated low-latency _instrumentation
library_. This instrumentation library has a type-safe API and a statically
typed export path for maximum performance.

Quent also generates a type-safe analysis library for reading stored events.

Quent's schema-centric approach aims to ensure that across the entire
performance analysis stack, all the way from the instrumentation side down to
analysis and visualization, everything stays in sync. This provides extensive
guardrails for humans and agents to build application-specific performance
analysis tools. No more event definitions drifting between producers and
consumers. No more instrumentation changes silently breaking analysis. No more
tools interpreting the same events differently.

<p align="center">
<img src="docs/figures/overview.svg" alt="Quent schema-driven instrumentation and analysis architecture" width="512">
</p>

[Semantic modules](#semantic-modules) are curated vertical slices of Quent’s
stack. Each semantic module can contribute semantics around basic schema
elements (i.e. entities, events, and their attributes), and potentially add
additional support for those semantics in instrumentation or analysis code
generation. This helps provide more guardrails during instrumentation or
analysis. Semantic modules can also include visualizations for user interfaces,
querying events through CLIs or MCP endpoints to support agent-in-the-loop
optimization efforts, and more.

For example, this [schema](examples/readme/model.yaml) defines three events for
one application-specific entity called `Task`.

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
let mut task = context.observer::<Task>().handle();
task.running()?;
task.paused("no input")?;
task.running()?;
task.finished()?;
```

After these events are exported, the generated analysis API inspects the events:

```rust
for task in store.entities::<Task>()? {
    println!("Task: {}", task.id().uuid());
    println!("Times run: {}", task.running().count());
    for pause in task.paused() {
        println!("Paused: {}", pause.reason());
    }
    if let Some(finished) = task.finished() {
        let timestamp = finished.timestamp();
        println!("Finished at {timestamp}");
    } else {
        println!("Never finished");
    }
}

// Example output (UUID and timestamp vary):
// Task: 01a27936-0a5e-7ac1-a204-660d63848d96
// Times run: 2
// Paused: no input
// Finished at 1797329914462864583 (ns since Unix epoch)
```

## Semantic Modules

Semantic modules are a distinctive feature of Quent. They are opt-in, composable
vertical slices of the performance analysis stack. They can add rules about
events, shape the instrumentation API, influence how events are exported and
analyzed, and provide well-curated UI, CLI, or MCP components.

Here's an example of a semantic module for declaring that events of some entity
must follow a sequence declared by a Finite-State-Machine. It augments three
layers:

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

Quent is currently developed around the use case of accelerated data-processing
engines. An elaborate example of how Quent is used to produce a domain-specific
analysis toolchain with a user interface in this domain is shown below:

![Quent overview demo](ui/docs/screenshots/demo.gif)

## Try it

To quickly get an idea of what the framework can do, open the
[live query-engine performance analysis UI](https://rapidsai.github.io/quent/simulator/#/profile/engine/01a07b4c-86ab-7971-97c1-24879c41910e/query/01a07b4c-86ab-7971-97c1-28ffb10dde0d/timeline).
It runs a simulated query-engine workload entirely in your browser and requires
no installation.

This simulator is one example of a performance-analysis application built with
Quent; it targets the query-engine domain. To run it locally, install
[Docker](https://docs.docker.com/compose/install/) with the Compose plugin, then
start the complete example from the repository root:

```bash
docker compose -f experimental/vibe/simulator/docker-compose.yml up --build
```

Open the
[simulated query timeline](http://localhost:8080/profile/engine/01a07b4c-86ab-7971-97c1-24879c41910e/query/01a07b4c-86ab-7971-97c1-28ffb10dde0d/timeline)
after the services start. Docker Compose serves the UI and analysis API, and
runs the simulator once to generate a sample query-engine dataset. The same
server exposes the agent-facing streamable-HTTP MCP endpoint at
<http://localhost:8080/mcp>. Press `Ctrl+C` to stop the stack.

For frontend development with Vite and hot reload, see the
[development guide](DEVELOPMENT.md#run-the-ui-development-server).

### Explore the modeling approach

The hosted
[Quent Schema Explorer](https://rapidsai.github.io/quent/schema/)
is a browser-based YAML schema editor and visualization tool. Use it to edit
example schemas and explore how Quent models entities, events, finite-state
machines, resources, and their relationships without installing anything.

## Status

Quent is still experimental and in early beta. Functionality remains incomplete
and bugs are expected. For now, it is distributed as a source-only Git tag. Also
see our [versioning policy](CONTRIBUTING.md#versioning) and
[model source compatibility](crates/yaml/README.md#compatibility-and-versioning-of-application-event-models-as-yaml-sources).

At the same time, Quent is already used or being evaluated in pioneering engines
such as the GPU-accelerated [SiriusDB](https://www.sirius-db.com/) and [cuDF
Polars](https://docs.rapids.ai/api/cudf/stable/cudf_polars/).

## Integrations

The [NVTX integration](integrations/nvtx/) captures NVTX annotations as Quent
events and provides analysis and visualization for recorded ranges.

## Cross-language integration

Quent generates one canonical Rust instrumentation library. When needed,
additional code generators can provide bindings over that implementation. This
keeps event behavior and exporter integration consistent across languages
without maintaining separate language-specific SDKs. The experimental
generators currently support C++ and Python:

- [`quent-schema-codegen-cpp`](experimental/vibe/codegen/cpp/) generates C++
  bindings with CXX.
- [`quent-schema-codegen-python`](experimental/vibe/codegen/python/) generates
  Python bindings and type stubs with PyO3.

## More information

- [Complete instrumentation and store examples](examples/)
- [Development guide](DEVELOPMENT.md)
- [Contributing guide](CONTRIBUTING.md)
