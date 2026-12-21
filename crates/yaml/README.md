# Quent YAML

## At a glance

Describe a worker with 16 threads and a job that requests four of them:

```yaml
quent: "0.2.0"
model: job_workload

entities:
  Worker:
    resource:
      - threads: { kind: occupancy, known-bounds: true }
    events:
      ready:
        attributes:
          - name: string
          - limits: { sets-resource-bounds: true }

fsms:
  Job:
    states:
      queued:
        initial: true
        attributes:
          - name: string
          - requested_threads: u64
        to: [running]
      running:
        attributes:
          - worker: { uses: Worker }
        to: [completed]
      completed: {}
```

The generated Rust API turns states, attributes, and resource usage into typed
calls:

```rust
use instrumentation::{Context, Job, JobWorkload, Noop, Worker, WorkerBounds, WorkerUsage};

let context = Context::<JobWorkload>::try_new(Noop)?;

let mut worker = context.observer::<Worker>().handle();
worker.ready("worker-1", WorkerBounds { threads: 16 })?;

let _job = context
    .observer::<Job>()
    .handle()
    .queued("compile", 4)
    .running(worker.as_entity_ref_with(WorkerUsage { threads: 4 }))
    .completed();
```

Misspelled states, invalid transitions, and malformed resource payloads become
compile errors. The full [job workload example](examples/job-workload/) is
runnable.

## Validate a model

Run the checker from the repository root:

```console
cargo run -p quent-yaml --bin quent-yaml-check -- path/to/model.yaml
```

The command exits unsuccessfully and prints source diagnostics when the model
is invalid. Pass `--warnings` before the path to also report constraints that
have no registered validator.

## Interactive tutorial

The browser tutorial presents the examples one at a time and includes short
multiple-choice checks. It is published at
<https://rapidsai.github.io/quent/tutorial/>.

Start its local development server from the repository root:

```console
pixi run mdbook serve docs/tutorial
```

Then open <http://localhost:3000>.

## Examples

Each example contains a YAML model and a program using its generated Rust
instrumentation API. The programs use a no-op exporter, so a successful run
has no output.

### Minimal model

Every model declares the Quent version used when writing the source and a model
name. This model defines a `Task` entity with two events. Each event can occur
once for each `Task` instance, but the model does not constrain their order.

- [YAML model](examples/minimal-model/model.yaml)
- [Instrumentation API usage](examples/minimal-model/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin minimal-model
```

### Event data

An event's `attributes` declare the data captured when it occurs. Attributes
have explicit types, which become argument types in the generated
instrumentation API.

- [YAML model](examples/event-data/model.yaml)
- [Instrumentation API usage](examples/event-data/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin event-data
```

### Repeated events

An event declared with `multi: true` can occur repeatedly for one entity
instance. Events are `once` by default and return an error when emitted again
for the same instance.

- [YAML model](examples/repeated-events/model.yaml)
- [Instrumentation API usage](examples/repeated-events/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin repeated-events
```

### Records

A record groups related fields into a reusable type. It becomes a struct in the
generated Rust instrumentation API.

- [YAML model](examples/records/model.yaml)
- [Instrumentation API usage](examples/records/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin records
```

### Entity references

A `ref` field links one entity to another entity of a declared type. It does not
define a hierarchy between them.

- [YAML model](examples/entity-references/model.yaml)
- [Instrumentation API usage](examples/entity-references/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin entity-references
```

### Scoped references

A `scope-ref` field defines a parent relationship. Scoped references are
validated as a hierarchy in addition to being type-checked entity references.

- [YAML model](examples/scoped-references/model.yaml)
- [Instrumentation API usage](examples/scoped-references/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin scoped-references
```

### Finite-state machines

An FSM declares the allowed lifecycle topology. The parser validates its
initial state, reachability, and final paths, and derives event cardinality from
the transitions. The generated instrumentation API emits state-entry events.
Transition order is model metadata and is not enforced at runtime.

- [YAML model](examples/finite-state-machine/model.yaml)
- [Instrumentation API usage](examples/finite-state-machine/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin finite-state-machine
```

### FSM self-loops

A self-loop allows an FSM to enter the same state repeatedly. The generated
event for that state has `multi` cardinality, while states without a cycle have
`once` cardinality.

- [YAML model](examples/fsm-self-loop/model.yaml)
- [Instrumentation API usage](examples/fsm-self-loop/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin fsm-self-loop
```

### Unit resources

`resource: true` declares an indivisible resource. Each `Thread` is scoped under
a `ThreadPool`. The task's scoped reference carries `ThreadUsage`, so the task
is scoped under and claims a specific thread while it is running.

- [YAML model](examples/unit-resource/model.yaml)
- [Instrumentation API usage](examples/unit-resource/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin unit-resource
```

### Resource capacities

A resource can expose a measured capacity instead of being indivisible. An
`occupancy` usage records a quantity held for the duration of an FSM state.

Put the capacity sequence directly under `resource`. To override a generated
record name, put the sequence under `resource.capacities` and set
`usage-record` or `bounds-record` alongside it.

- [YAML model](examples/resource-capacity/model.yaml)
- [Instrumentation API usage](examples/resource-capacity/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin resource-capacity
```

### Bounded resources

`known-bounds: true` gives a capacity an explicit bound. An attribute marked
with `sets-resource-bounds: true` carries the generated bounds record whenever
the bound changes.

- [YAML model](examples/bounded-resource/model.yaml)
- [Instrumentation API usage](examples/bounded-resource/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin bounded-resource
```

### Job workload

This capstone combines an FSM, event attributes, and measured resource usage.
A worker publishes its thread limit. A job records how many threads it requests
and how many it occupies while running.

- [YAML model](examples/job-workload/model.yaml)
- [Instrumentation API usage](examples/job-workload/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin job-workload
```

## Log sinks

A `logs:` entry declares an entity-scoped logging sink. Its ordered levels
become repeatable events with an implicit `message: string` attribute:

```yaml
logs:
  AppLog:
    levels:
      - name: trace
      - name: debug
      - name: info
      - name: warning
      - name: error
```

Common and level-specific attributes use the ordinary field syntax. A sink can
use common attributes to preserve information supplied by a logging facade:

```yaml
logs:
  AppLog:
    doc: Application logging sink.
    attributes:
      - target: string
      - file: string
      - line: u32
      - module: string
      - thread_name: string
    levels:
      - name: info
        doc: Informational messages.
      - name: error
        attributes:
          - error_code: u32
```

Only `message` has built-in meaning. Names such as `target`, `file`, `line`, and
`module` are ordinary attributes. This example requires every call to provide
them; another model may leave them out, rename them, or change their types.

A log declaration may contain ordinary events when another constraint needs
them. These events are not log levels and do not receive an implicit `message`
attribute. For example, a one-time event can attach each log instance to a
reference tree without repeating the parent reference on every message:

```yaml
entities:
  Application:
    events:
      started: {}

logs:
  AppLog:
    events:
      initialized:
        attributes:
          - application: { scope-ref: Application }
    levels:
      - name: info
      - name: error
```

- [YAML model](examples/log-sink/model.yaml)
- [Instrumentation API usage](examples/log-sink/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin log-sink
```

## Metrics

An entry under `metrics:` declares a metric entity. A metric entity represents
a time series of values.

The application records samples of the value by calling the generated event
methods. Each entry under `samples` generates a repeatable event with a required
`value` attribute of the metric's declared `type`.

```yaml
entities:
  Worker:
    events:
      started: {}

metrics:
  QueueDepth:
    type: u64
    unit: "{item}"
    attributes:
      - average_batch_size: f64
    events:
      initialized:
        attributes:
          - worker: { scope-ref: Worker }
    samples:
      enqueued:
        attributes:
          - priority: u8
      dequeued:
        attributes:
          - context: dynamic
```

The `type` must be a signed integer, unsigned integer, or floating-point type.
An optional `unit` describes the sample values. A metric must declare at
least one sample event.

Declare shared fields under the metric's `attributes` key to add them to every
sample event. Here, `average_batch_size` records the average number of items
per operation over an interval chosen by the application.
Each sample can also declare its own typed or dynamic attributes. Shared and
sample-specific attribute names must be distinct, and `value` is reserved for
the generated sample field.

Entries under `events` use the ordinary event syntax. For example,
`initialized` establishes the parent relationship once per queue. Event
names are shared across `events` and `samples` within each metric.

## NVTX capture

Set `nvtx: true` under the top-level `integrations` key so Quent can record
NVTX events through your application's schema. This adds the
`quent::nvtx::Capture` entity and its events to the schema. At least one entity
must declare an [OS process](#operating-system) attribute on a once-only event.

```yaml
integrations:
  nvtx: true

entities:
  Process:
    events:
      started:
        attributes:
          - identity: { os: process }
```

See the `quent-nvtx-events` crate documentation for the generated types and
the [NVTX integration guide](../../integrations/nvtx/README.md#using-it) for
how to capture events in your application.

## Type reference

Scalar attributes support `bool`, `string`, `uuid`, `dynamic`, `u8`, `u16`,
`u32`, `u64`, `i8`, `i16`, `i32`, `i64`, `f32`, and `f64`. A declared record
name can also be used as a type.

Composite types use mapping forms:

| YAML                         | Meaning                          |
| ---------------------------- | -------------------------------- |
| `{ list: string }`           | List of strings                  |
| `{ option: u64 }`            | Optional `u64`                   |
| `ref`                        | Reference to any entity          |
| `{ ref: Worker }`            | Reference to a `Worker`          |
| `{ ref: Worker, data: u64 }` | `Worker` reference carrying data |

Composite forms can nest. For example, `{ option: { list: string } }` is an
optional list of strings.

Semantic modules add these type forms:

### Reference tree

| YAML                      | Meaning                       |
| ------------------------- | ----------------------------- |
| `{ scope-ref: Pipeline }` | Tree-forming entity reference |

### Resource

| YAML               | Meaning                  |
| ------------------ | ------------------------ |
| `{ uses: Memory }` | Resource usage reference |

### Operating system

| YAML              | Meaning                           |
| ----------------- | --------------------------------- |
| `{ os: process }` | Operating-system process identity |
| `{ os: thread }`  | Operating-system thread identity  |

## Complete model

The [simple model](../../examples/simple/model.yaml)
combines records, references, FSMs, and event attributes in one larger example.
Its
[instrumentation crate](../../examples/simple/instrumentation/src/lib.rs)
configures an exporter and uses the generated instrumentation API.

## Directed acyclic graphs

A DAG uses entity types for the graph, its vertices, and its directed edges.
Each vertex and edge records its containing DAG through a typed reference. Each
edge also records typed source and target vertex references.

- [YAML model](examples/dag/model.yaml)
- [Instrumentation API usage](examples/dag/src/main.rs)

Run the example from the repository root:

```console
cargo run --manifest-path crates/yaml/examples/Cargo.toml --bin dag
```

An entity's `dag` declaration assigns its graph role:

| YAML          | Meaning                                   |
| ------------- | ----------------------------------------- |
| `dag: true`   | DAG entity                                |
| `dag: false`  | No DAG role; equivalent to omitting `dag` |
| `dag: vertex` | Vertex entity                             |
| `dag: edge`   | Directed-edge entity                      |

These declarations are accepted on ordinary entities and FSM entities. On an
FSM, topology fields are state attributes.

Vertex and edge events declare topology through fields whose `dag` mappings
also create targeted entity references:

| YAML                        | Meaning                                          |
| --------------------------- | ------------------------------------------------ |
| `dag: { in: Plan }`         | Reference to the containing `Plan` DAG           |
| `dag: { source: Operator }` | Reference to the edge's source `Operator` vertex |
| `dag: { target: Operator }` | Reference to the edge's target `Operator` vertex |

Every vertex and edge must declare exactly one field with `dag: { in: ... }` in
a once-event. A directed edge must declare exactly one `source` and one `target`
relation in that same event. Both endpoint types must be vertices belonging to
the same DAG type as the edge. These are schema-level checks; instance
membership and acyclicity must be validated after emitted events are
reconstructed.

## Compatibility and versioning of application event models as YAML sources

Write the version of Quent used when writing the YAML source in the `quent`
field:

```yaml
quent: "0.2.0"
model: minimal

# ...
```

The parser accepts versions in the range `>=0.2, <0.3`. See the
[versioning policy](../../CONTRIBUTING.md#versioning).
