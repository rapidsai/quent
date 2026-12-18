# Performance

> **TL;DR:**
>
> **What is the Quent configuration with the lowest possible latency?**
>
> Try `channel-per-thread-indexed` and `clock-quanta` on `quent-instrumentation`
> if the slot limit and clock trade-offs explained below suit your application.
>
> **What else can I do to reduce overhead?**
>
> Consider how long your program takes to calculate attribute values. This might
> add overhead to the program that wasn't there before you instrumented it,
> since you might not have been doing those calculations before. Also, don't
> spam too many events from your critical path.

Quent is very fast by default, but it can be made even faster by leveraging
certain approaches enabled by Cargo features. The trade-offs are explained here.

Only if you need more performance, it might be interesting to read on. If your
program behaves well enough, these Cargo features can help easily gain some
performance without changing anything else.

## What happens when I emit an event through the instrumentation API?

By default, Quent uses a concurrent multi-producer, single-consumer channel from
[Tokio](https://tokio.rs/) to move events created by instrumentation calls into
a task running on a background thread that deals with exporting events.

## What is the overhead of Quent?

The default MPSC channel used keeps the latency of instrumentation calls low,
since it moves most of the work involved in exporting to a background thread. In
isolation, instrumentation calls do not slow down the instrumented program much.
Depending on the system, the event pattern and especially on how many threads
are emitting events simultaneously, the latency is typically in the order of
tens to hundreds of nanoseconds per call. You can measure this with
`quent-bench` for your system.

However, Quent is instrumentation-based, which means you decide where you call
instrumentation events in your code, how many attributes you put in your events,
and how much work is involved in obtaining those attributes.

Therefore, there is no way to answer the question "What is the overhead of
Quent?" without asking yourself these questions first:

1. **How many events are you going to produce in your critical path?**

The minimum amount of overhead added is this number multiplied by the latency of
bare instrumentation calls. But if many threads emit events at the same time,
there can be some contention on writing to the channel and the latency can
significantly increase.

2. **How long does it take you to obtain the attribute values of those events in
   your critical path?**

Add this latency too.

3. **How many events are you going to create per second (throughput)?**

This is tricky to do back-of-the-envelope math for to arrive at some estimation.
The overhead depends on many factors related to how exporters work.
Nevertheless, it is important to understand that if you produce an excessive
amount of events, then the background threads dealing with exporting will start
eating up a lot of your system's resources. So even if the latency of
instrumentation calls remains low, it might slow down the entire program as the
background threads will eat up a lot of resources such as memory, CPU cycles,
and I/O.

Once you have a clear answer to these questions, and you have carefully
considered what you are doing to instrument your program, you may still not be
satisfied with the overhead that Quent adds. In this case, read on.

## Can I reduce the latency of instrumentation calls?

Choose a channel by setting Cargo features on your `quent-instrumentation`
dependency. If another dependency enables a channel feature, it also applies
to your code. You cannot choose a different channel for each `Context`.

### Shared Tokio channel (default)

Leave both per-thread features disabled to use Tokio.

#### Pros

- Threads share one queue per entity type and context, keeping memory use low.
- Sending an event wakes an idle receiver without waiting for a polling
  interval.

#### Cons

- Concurrent writes to the same queue can increase instrumentation latency.

### Per-thread queues (`channel-per-thread`)

Each thread gets a separate queue for each entity type it uses in a context.

#### Pros

- Writers avoid contention with other threads on the same queue.
- There is no fixed limit on the number of active contexts.
- Producers do not need to wake the exporter for each event.

#### Cons

- Each call looks up the queue in a thread-local hash map.
- Queue buffers allocate on first use and can retain memory after a burst.
- An idle exporter polls every 1 ms, so events may wait for the next poll.

### Indexed per-thread queues (`channel-per-thread-indexed`)

This feature enables `channel-per-thread` and uses a thread-local slot for
each active observer. Queue allocation and exporter polling work the same way
as above.

#### Pros

- Writers still have separate queues.
- Each call accesses its queue directly, avoiding the hash map lookup.

#### Cons

- Every thread reserves space for all configured slots, even for entity types
  it never uses.
- Context creation fails if any entity type runs out of slots.

The default of one slot per entity type assumes that each process needs only
one active context per model. To support multiple active contexts for the
same model, set `channel_slots` in `quent_instrumentation_build::Options`
to a value from 1 to 64. A handle or observer that outlives its context keeps
that entity's slot until the last owner drops. No-op contexts use no slots.

### Clock source

Generated instrumentation calls read the clock unless you supply a timestamp
or use the no-op exporter. By default, Quent uses Rust's `std::time::Instant`.
Enable `clock-quanta` to use Quanta's clock instead.

#### Pros

- Quanta can reduce the cost of reading a timestamp on supported hardware.

#### Cons

- The first timestamp read may block while Quanta calibrates its clock.

## What happens when I stop instrumentation?

Dropping the model `Context` starts shutdown for an entity only if no observers
or handles for that entity remain. Otherwise, shutdown starts when you drop the
last observer or handle.

With both Tokio and `channel-per-thread`, dropping the last owner waits for
Quent to forward all queued events to the exporter and for the exporter to
finish shutting down.

Drop the last owner of an active pipeline outside a Tokio runtime or on a
multi-threaded Tokio runtime. Dropping it inside a task on a current-thread
Tokio runtime panics because shutdown blocks the calling thread.

Quent logs exporter errors. A successful instrumentation call does not
guarantee that a file or remote collector has saved the event.

## In what order will my events be exported?

This totally depends on the exporter. The simple "filesystem" exporters
`ndjson`, `postcard`, and `messagepack` simply export in the order at which
events arrive on the receiving side of the event channel.

With `channel-per-thread`, events from one thread stay in order except during
thread-local destruction, when events may reach the exporter before that
thread's earlier events. Events from different threads may reach the exporter
in a different order from when they were created.

Since every event has a timestamp (and for finite-state-machines also a sequence
number), this usually doesn't matter, as in analysis you'll order them by
timestamp anyway. But if two threads emit events through separate handles for
the same entity, coordinate those threads if event order matters,
because even the most "correct" timestamping mechanism that Quent could possibly
use today has caveats (also see the `quent-time` crate, this is a whole
rabbithole on its own). You can only make this potentially worse through
different / faster clock configurations. If you want to be sure, do not use
`clock-quanta`.
