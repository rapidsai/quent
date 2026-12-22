# `quent-bench`

`quent-bench` measures instrumentation latency and end-to-end file export
throughput. Run them separately with `quent-bench instrumentation latency`
and `quent-bench instrumentation throughput`. Throughput requires at least
one file exporter.

## Run

From the repository root:

```sh
pixi run cargo run --release -p quent-bench -- instrumentation latency --frameworks quent --empty-loop --num-batches 1000 --batch-size 60 --num-warmup-batches 10 --batch-pause-us 40
pixi run cargo run --release -p quent-bench -- instrumentation throughput --events 100000
```

`quent-bench` builds implementations when needed and runs each case in a
separate process. Cases run sequentially so their global resources do not
overlap. It prints a summary table and writes a JSON report. Each case contains
the selected measurement under `latency` or `throughput`.

### Shared arguments

| Argument               | Default          | Meaning                                                                                 |
| ---------------------- | ---------------- | --------------------------------------------------------------------------------------- |
| `--frameworks`         | `quent`          | Frameworks to measure, as a comma-separated list. Other frameworks are WIP.             |
| `--event-shape`        | All shapes below | Event payloads to measure, as a comma-separated list.                                   |
| `--threads`            | `1,2,4`          | Concurrent caller threads, as comma-separated positive counts.                          |
| `--export-dir PATH`    | Linux `/dev/shm`  | Existing writable parent directory for temporary event files.                           |
| `--output PATH`        | Generated file   | JSON report path.                                                                       |

The default report path is
`benchmarks/results/results-YYYY-MM-DD-HH-MM-SS-pidN.json`, using
local time.

Both subcommands default to RAM-backed storage for file exporters. On Linux,
the runner uses `findmnt` to verify that `/dev/shm` is tmpfs. If that check
fails, the directory is unwritable, or the host runs another operating system,
specify `--export-dir`. No-op exporters need no export directory.

To measure exports on a particular disk, select a directory on that disk:

```sh
pixi run cargo run --release -p quent-bench -- instrumentation throughput --export-dir /mnt/nvme
```

Each case writes to its own temporary subdirectory and removes it after
verification. Allow enough space for the largest case. Filesystem caching
still applies. The report records `system.export_storage` as `ram-backed` for
the verified default and `unspecified` for any explicit `--export-dir`. Explicit
paths skip filesystem detection. Runs without file exporters record `null`.

### Latency arguments

| Argument               | Default          | Meaning                                                                                 |
| ---------------------- | ---------------- | --------------------------------------------------------------------------------------- |
| `--empty-loop`         | Off              | Add an empty-loop measurement for each selected language.                               |
| `--num-batches`        | `1000`           | Measured batches per thread.                                                            |
| `--batch-size`         | `60`             | Calls or empty-loop iterations per thread in each batch.                                |
| `--num-warmup-batches` | `10`             | Untimed batches before measurement.                                                     |
| `--batch-pause-us`     | `40`             | Minimum per-thread busy wait between batches, in microseconds. Set to `0` for no pause. |
| `--no-preflight-call`  | Off              | Skip one untimed call or empty-loop iteration per thread.                               |

### Throughput arguments

`--events N` sets the number of events per producer thread per burst (default
`100000`). `--bursts N` sets the number of bursts per configuration (default
`1`). Both counts must be positive.
The throughput command skips the no-op exporter.

### Framework-specific options

#### Quent

| Argument           | Default                       | Meaning                                                  |
| ------------------ | ----------------------------- | -------------------------------------------------------- |
| `--quent-channel`  | `tokio,per-thread`            | Select channels from a comma-separated list.             |
| `--quent-clock`    | `std,quanta`                  | Select instrumentation clocks from `std` and `quanta`.   |
| `--quent-exporter` | `noop,ndjson,msgpack,postcard` | Select exporters from a comma-separated list.            |

`tokio` uses Quent's default unbounded mpsc channel and appears as `quent` in
case labels. `per-thread` enables the `channel-per-thread` Cargo feature and
appears as `quent-pt`. `quanta` enables the `clock-quanta` Cargo feature,
adding `-quanta` to the case label (`quent-quanta` or `quent-pt-quanta`).
The JSON report records the channel and clock as separate Quent options. Both
clocks are benchmarked by default; use `--quent-clock std` or
`--quent-clock quanta` to select one.
Each combination is built separately and runs in a separate process. The
channels' different shutdown guarantees are documented in
[`crates/instrumentation/PERFORMANCE.md`](../crates/instrumentation/PERFORMANCE.md).
The benchmark's own batch timing uses `std::time::Instant` for all combinations.

Available `--quent-exporter` values:

| Value      | Behavior                                                       |
| ---------- | -------------------------------------------------------------- |
| `noop`     | Discards events.                                               |
| `ndjson`   | Writes NDJSON to temporary files.                              |
| `msgpack`  | Writes length-prefixed MessagePack records to temporary files. |
| `postcard` | Writes length-prefixed Postcard records to temporary files.    |

Quent creates one context and observer pipeline per measurement, with one entity
handle per thread. File exporters serialize and write during measurement.
After draining, the benchmark counts exported records. The no-op path may drop
prepared strings during timing.

### Event shapes

Each call emits one event with the selected explicit attributes. Quent's
`instr_call` also contains a timestamp and entity UUID, including for `empty`.
Payloads are prepared outside timing.

| Shape          | Explicit attributes                                                       |
| -------------- | ------------------------------------------------------------------------- |
| `empty`        | None                                                                      |
| `u8`           | `value: u8`                                                               |
| `u64`          | `value: u64`                                                              |
| `short-string` | `value: string` (8-16 bytes)                                              |
| `long-string`  | `value: string` (128-256 bytes)                                           |
| `all`          | `small: u8`, `large: u64`, `short: string`, `long: string` (same lengths) |

## Measurement

The latency benchmark groups instrumentation calls into batches and reports an
average per call for each batch. Instrumentation calls can cost about as much
as, or less than, reading a monotonic clock. Timing each call separately would
add clock overhead comparable to the call itself, so each pair of clock reads is
spread across `--batch-size` calls.

The benchmark simulates time spent on other CPU work between instrumentation
bursts by having each thread busy-wait for `--batch-pause-us`. A pause of `0`
runs batches without a requested delay.

The measurement proceeds as follows across all implementations / languages:

1. Each thread makes one untimed preflight call by default so any potential lazy
   first-call setup overhead stays outside measurements.
2. Each thread prepares all batch payloads before the first batch barrier.
   Threads meet at a barrier before every batch.
3. Each thread runs `--num-warmup-batches` batches without recording time, to
   exercise the call path before measurement.
4. For each measured batch, every thread reads a monotonic clock, makes
   `--batch-size` calls, then reads the clock again.
5. Threads meet at another barrier, then busy-wait for at least
   `--batch-pause-us` before the next batch when the pause is nonzero.

Rust benchmarks use a spin barrier so producers can start short batches
together. They require one available logical CPU per producer and return an
error if the system cannot report available parallelism. By default, the runner
skips thread counts that exceed the available CPUs. If you explicitly request
an unsupported count with `--threads`, the runner exits before building any
benchmark binaries.

For each measured batch, the harness checks whether all producers overlap
for at least 80% of the shortest producer's elapsed time. A zero-length interval
fails the check. If fewer than 80% of batches pass, the harness warns that
the results may reflect too little concurrency. Try increasing `--batch-size`
or reducing `--threads`. The report still includes all measured batches.

For active exporters, the benchmark prints `Backlog before shutdown` to stderr
after each case. This estimates how many events were still queued or being
processed when measurement ended, as a count and percentage of all emitted
events. Outstanding events can still be exported during shutdown.

A large backlog may indicate that the exporter cannot keep up with the
producers. If you want to measure instrumentation latency under less exporter
contention, try increasing `--batch-pause-us`.

The benchmark reports `sum(thread_batch_elapsed_ns) / (threads * num_batches *
batch_size)` in nanoseconds per call, plus sample standard deviation and
nearest-rank p50/p95/p99 of batch averages.

The report also gives total calls and calls without a retained event. These
counts include warmup and optional preflight calls. No-op exporters discard all
calls by design. The empty loop has no event, so its discarded count is unset.

With `--empty-loop`, `quent-bench` times empty-loop iterations using the same
batch schedule. This gives a rough indication of loop and timing overhead.
Compilers may optimize an instrumentation loop differently, so the empty-loop
result is not subtracted from event measurements.

### File export throughput

To reproduce the CI workload on Linux with a RAM-backed temporary directory:

```sh
pixi run --frozen cargo run --release --locked -p quent-bench -- instrumentation throughput --events 100000 --bursts 30
```

Each configuration runs its bursts sequentially in one process. Every burst
uses a fresh pipeline, producer threads and temporary directory. Producers
emit prepared events continuously without preflight, warmup or pauses.
Wall time starts at the earliest producer's first timed call and ends
after all producers have joined and the exporter has drained and shut down.
This includes first-call setup. It does not measure durable disk writes.

After timing each burst, the benchmark verifies the exported event count
and fails the run on a mismatch. The JSON case's `throughput.events` is the
event count per burst across all threads. Each entry in `throughput.bursts`
records `elapsed_ns` and `bytes` in event files, including record framing
and excluding model metadata.

The CLI and simple plot show the arithmetic mean of the individual burst
rates. The Throughput tab ranks configurations by descending mean rate in
events/s or bytes/s. With multiple bursts, the advanced plot shows a box plot
and one dot per burst. These samples show variation within a run. Bursts on
the same host can share sources of noise.

Byte rates use decimal SI prefixes (e.g. MB/s). The CLI displays RAM with
binary IEC prefixes (e.g. GiB). Empty loops and no-op exporters have no
throughput result.

### Clock sources

- **Rust:** `std::time::Instant::now()` starts each measured batch and
  a second call ends it. On Linux, `Instant` currently uses
  `clock_gettime(CLOCK_MONOTONIC)`. On macOS, it uses
  `clock_gettime(CLOCK_UPTIME_RAW)`. See the
  [Rust documentation](https://doc.rust-lang.org/std/time/struct.Instant.html).

## Why `quent-bench`?

`quent-bench` applies the same measurement protocol across languages. Matching
that protocol with separate frameworks such as Criterion, Google Benchmark, and
pyperf would be harder.

## Plot reports

Select a tab and copy the page URL to link directly to
`#instrumentation/latency` or `#instrumentation/throughput`. If only one report
is available, the viewer opens that tab.

From the repository root, install the plot page dependencies once and start the
development server:

```sh
pixi run pnpm --dir experimental/vibe/bench-plot install --frozen-lockfile
pixi run pnpm --dir experimental/vibe/bench-plot dev
```

Open the URL printed by Vite. The page selects the newest report for
each subcommand in `benchmarks/results` independently. Each tab shows its own
run metadata and provides its own JSON download. The page updates when a new
report appears.

To build a static snapshot in `benchmarks/results/site`:

```sh
pixi run pnpm --dir experimental/vibe/bench-plot build
```

To create one self-contained HTML file that opens directly in a browser:

```sh
pixi run pnpm --dir experimental/vibe/bench-plot build:single
```

The file is written to `benchmarks/results/benchmark-plot.html`.
Set `VITE_BENCH_WARNING` when building to show a warning box above the plots.
The CI page uses it to identify the standard GitHub-hosted Actions runners used
for its measurements.
