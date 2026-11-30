# Metric Streams

Declare a metric stream under `metrics:` to record a series of timestamped
values. This model records the depth of a queue after each enqueue and dequeue.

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

## Record samples

Each entry under `samples` generates a repeatable event with a required
`value` field of the stream's numeric `type`. In this example, both
`enqueued` and `dequeued` record the depth **after** the operation.
The application chooses when to report each measurement, and Quent timestamps
the event when it is emitted. The optional `unit` describes the value.
Here, `{item}` indicates that the depth is a count of items.

Sample events can carry different attributes. The `enqueued` event records
a typed `priority`, and the `dequeued` event carries a `dynamic` record
whose fields are selected at run time. See [Dynamic attributes] for how to
construct those records.

## Identify and scope a stream

Create one `QueueDepth` handle per queue. All samples emitted through the
same handle belong to one time series, even when the event name or attribute
values vary.

The ordinary `initialized` event uses `scope-ref` to attach the stream to
its parent worker once. Use `ref` for an ordinary association, such as a
link from a sample to the job that changed the queue depth. See
[Entity references] for both forms.

## Full code

- [YAML model][yaml-model]
- [Rust source][rust-source]
- [C++ source][cpp-source]
- [Python source][python-source]

[Dynamic attributes]: ../../schema/dynamic-attributes.md
[Entity references]: ../../schema/entity-references.md
[yaml-model]: https://github.com/rapidsai/quent/blob/main/crates/yaml/examples/metric-stream/model.yaml
[rust-source]: https://github.com/rapidsai/quent/blob/main/crates/yaml/examples/metric-stream/src/main.rs
[cpp-source]: https://github.com/rapidsai/quent/blob/main/experimental/vibe/codegen/cpp/example/tutorial/metric-stream/main.cpp
[python-source]: https://github.com/rapidsai/quent/blob/main/experimental/vibe/codegen/python/example/tutorial/metric-stream/main.py
