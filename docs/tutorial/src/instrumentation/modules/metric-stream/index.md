# Metrics

A metric entity tracks a numeric quantity over time. You can designate its
events to record samples of that quantity. The values and timestamps of those
events form a time series.

Add the metric entity's name under `metrics:`, then use these keys:

- `type` is the numeric type shared by all sample values. Use an integer or
  floating-point type.
- `unit` optionally describes what the values are measured in.
- `attributes` adds a definition of fields shared across every sample event.
- `samples` defines one or more sample events. Each definition generates a
  repeatable event with a required `value` field. Use `attributes` under a
  sample event to add fields specific to that event.
- `events` optionally declares ordinary events, such as an initialization
  event that attaches the metric to a parent.

Shared and sample-specific attribute names must be distinct. The generated
field reserves the name `value`. Event names must be distinct across
`events` and `samples`.

The metric and its sample events also accept `doc`, `constraints`, and
`metadata`. See [Schema annotations].

## Example

This model records queue depth after each enqueue and dequeue.

```yaml
{{#include ../../../../../../crates/yaml/examples/metric-stream/model.yaml}}
```

```rust
{{#include ../../../../../../crates/yaml/examples/metric-stream/src/main.rs:9:}}
```

```cpp
{{#include ../../../../../../experimental/vibe/codegen/cpp/example/tutorial/metric-stream/main.cpp:6:}}
```

```python
{{#include ../../../../../../experimental/vibe/codegen/python/example/tutorial/metric-stream/main.py:4:}}
```

## Sampling

For now, the application decides when to take each sample. The instrumentation
API may support periodic sampling in the future.

## Relation to the [resource] mod

If a [resource] entity is used by a large volume of other entities, the size of
the event data can grow substantially. If you don't necessarily want to trace
every single usage of a [resource], then a metric can be a good
alternative.

For example, an application can sample the total bytes in use in a memory pool
at an interval it chooses. Sampling less often reduces event volume, but brief
spikes between samples may go unrecorded.

## Full code

- [YAML model][yaml-model]
- [Rust source][rust-source]
- [C++ source][cpp-source]
- [Python source][python-source]

[Entity references]: ../../schema/entity-references.md
[resource]: ../resource/index.md
[Schema annotations]: https://github.com/rapidsai/quent/blob/main/crates/schema/src/lib.rs#L50-L68
[yaml-model]: https://github.com/rapidsai/quent/blob/main/crates/yaml/examples/metric-stream/model.yaml
[rust-source]: https://github.com/rapidsai/quent/blob/main/crates/yaml/examples/metric-stream/src/main.rs
[cpp-source]: https://github.com/rapidsai/quent/blob/main/experimental/vibe/codegen/cpp/example/tutorial/metric-stream/main.cpp
[python-source]: https://github.com/rapidsai/quent/blob/main/experimental/vibe/codegen/python/example/tutorial/metric-stream/main.py
