# Metrics

A metric entity tracks a numeric quantity over time. You can designate its
events to record samples of that quantity. The values and timestamps of those
events form a time series.

For example, an application can sample the total bytes in use in a memory pool
at an interval it chooses. Sampling less often reduces event volume, but brief
spikes between samples may go unrecorded. Use the [Resource module] when you
need to record individual resource claims and releases.

## YAML model

This model records queue depth after each enqueue and dequeue.

```yaml
{{#include ../../../../../../crates/yaml/examples/metric-stream/model.yaml}}
```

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

## Instrumentation API

The application decides when to take each sample. In this example,
`initialized` attaches the metric to a worker using the `scope-ref` field.
Both `enqueued` and `dequeued` record the new queue depth in the same time
series. The enqueue sample also records a priority, and the dequeue sample
records dynamic attributes.

```rust
{{#include ../../../../../../crates/yaml/examples/metric-stream/src/main.rs:9:}}
```

```cpp
{{#include ../../../../../../experimental/vibe/codegen/cpp/example/tutorial/metric-stream/main.cpp:6:}}
```

```python
{{#include ../../../../../../experimental/vibe/codegen/python/example/tutorial/metric-stream/main.py:4:}}
```

<div class="badger-note">
  <div class="badger-mark" role="img" aria-label="Quent honey badger">
{{#include ../../../../../../ui/public/logo.svg}}
  </div>
  <div>
    <strong>Key point</strong>
    <p>A metric can record samples through multiple events. Each event supplies a value and can carry its own attributes.</p>
  </div>
</div>

<section class="check-yourself" data-lesson="metric-stream">
  <h2>Check yourself</h2>
  <fieldset data-answer="a" data-explanation="Both sample events belong to QueueDepth, so their values contribute to the same time series for that metric instance.">
    <legend>Where are the values from <code>enqueued</code> and <code>dequeued</code> recorded?</legend>
    <label><input type="radio" name="qMetricA" value="a"> In the same queue-depth time series</label>
    <label><input type="radio" name="qMetricA" value="b"> In a separate time series for each event</label>
    <p class="question-feedback"></p>
  </fieldset>
  <fieldset data-answer="b" data-explanation="The scope-ref field on initialized links QueueDepth to its parent Worker.">
    <legend>Which event attaches <code>QueueDepth</code> to a <code>Worker</code>?</legend>
    <label><input type="radio" name="qMetricB" value="a"> <code>enqueued</code></label>
    <label><input type="radio" name="qMetricB" value="b"> <code>initialized</code></label>
    <p class="question-feedback"></p>
  </fieldset>
  <button type="button" class="check-answers">Check answers</button>
  <p class="quiz-result" aria-live="polite"></p>
</section>

## Full code

- [Rust source][rust-source]
- [C++ source][cpp-source]
- [Python source][python-source]

[Resource module]: ../resource/index.md
[Schema annotations]: https://github.com/rapidsai/quent/blob/main/crates/schema/src/lib.rs#L50-L68
[rust-source]: https://github.com/rapidsai/quent/blob/main/crates/yaml/examples/metric-stream/src/main.rs
[cpp-source]: https://github.com/rapidsai/quent/blob/main/experimental/vibe/codegen/cpp/example/tutorial/metric-stream/main.cpp
[python-source]: https://github.com/rapidsai/quent/blob/main/experimental/vibe/codegen/python/example/tutorial/metric-stream/main.py
