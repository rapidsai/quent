# Metric Streams

A metric stream tracks one quantity over time. Each sample has a numeric
value and a timestamp.

To declare a stream, add its entity name under the top-level `metrics:` key.
Under that name, use these keys.

- `type` is the numeric type shared by all sample values. Use an integer or
  floating-point type.
- `unit` optionally describes what the values are measured in.
- `samples` names one or more sample events. Each name generates a repeatable
  event with a required `value` field. Use `attributes` under a sample event
  to add fields specific to that event.
- `events` optionally declares ordinary events, such as an initialization
  event that attaches the stream to a parent.

The stream and its sample events also accept `doc`, `constraints`, and
`metadata`.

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

## Record samples

Both `enqueued` and `dequeued` record the depth **after** the operation.
The application chooses when to report each measurement, and Quent timestamps
the event when it is emitted. The unit `{item}` indicates that the depth is a
count of items.

The `enqueued` event records a typed `priority`, and the `dequeued` event
carries a `dynamic` record whose fields are selected at run time. See
[Dynamic attributes] for how to construct those records.

## Identify and scope a stream

Create one `QueueDepth` handle per queue. All samples emitted through the
same handle belong to one time series, even when the event name or attribute
values vary.

The ordinary `initialized` event uses `scope-ref` to attach the stream to
its parent worker once. Use `ref` for an ordinary association, such as a
link from a sample to the job that changed the queue depth. See
[Entity references] for both forms.

## Relation to the [resource] mod

If a [resource] entity is used by a large volume of other entities, the size of
the event data can grow substantially. If you don't necessarily want to trace
every single usage of a [resource], then a metric stream can be a good
alternative.

For example, an application can sample the total bytes in use in a memory pool
at an interval it chooses. Sampling less often reduces event volume, but brief
spikes between samples may go unrecorded.

## Full code

- [YAML model][yaml-model]
- [Rust source][rust-source]
- [C++ source][cpp-source]
- [Python source][python-source]

[Dynamic attributes]: ../../schema/dynamic-attributes.md
[Entity references]: ../../schema/entity-references.md
[resource]: ../resource/index.md
[yaml-model]: https://github.com/rapidsai/quent/blob/main/crates/yaml/examples/metric-stream/model.yaml
[rust-source]: https://github.com/rapidsai/quent/blob/main/crates/yaml/examples/metric-stream/src/main.rs
[cpp-source]: https://github.com/rapidsai/quent/blob/main/experimental/vibe/codegen/cpp/example/tutorial/metric-stream/main.cpp
[python-source]: https://github.com/rapidsai/quent/blob/main/experimental/vibe/codegen/python/example/tutorial/metric-stream/main.py
