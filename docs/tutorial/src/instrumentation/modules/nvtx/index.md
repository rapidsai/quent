# NVTX

NVTX lets an application annotate its work with marks and ranges. A mark records
a point in time. A range records the start and end of an operation. With NVTX
capture installed, those annotations become Quent events and go through the
application's configured exporter alongside its other telemetry.

## YAML model

```yaml
{{#include ../../../../../../integrations/nvtx/example/model.yaml}}
```

`integrations.nvtx: true` adds the standard `quent::nvtx::Capture` entity and
its event records to the schema. The schema must include an entity that
represents an [OS process](../operating-system/index.md). Here, the `identity`
field on `Process.started` records the native process ID. The worker emits
`Thread.started` with its native thread ID and a scope reference to its process.
An NVTX push/pop range carries the calling thread ID, so analysis can match the
range to the worker within that process.

Installing the bridge creates a `Capture` instance. Its `initialized` event
refers to the process entity by its Quent UUID. Supply the process that makes
the NVTX calls so analysis can associate the stream with the right process.

## Instrumentation API

In Rust and C++, pass the application context's `Capture` observer to the
bridge. Install it before making the NVTX calls you want to record. Python's
generated API can emit capture events explicitly. It does not install an NVTX
hook or capture calls made by Python libraries.

```rust
{{#include ../../../../../../integrations/nvtx/example/src/main.rs:9:}}
```

```cpp
#include "quent.hpp"

#include <cstdint>
#include <nvtx3/nvToolsExt.h>
#include <sys/syscall.h>
#include <thread>
#include <unistd.h>

std::uint32_t native_process_id() {
  return static_cast<std::uint32_t>(getpid());
}

std::uint64_t native_thread_id() {
  return static_cast<std::uint64_t>(syscall(SYS_gettid));
}

int main() {
  auto context = quent::Context::ndjson("events");
  auto process = context.process_observer()->handle();
  process.started({{native_process_id()}});

  auto observer = context.quent_nvtx_capture_observer();
  auto capture = quent::ScopedNvtxCapture::install(*observer, process.id());
  auto thread = context.thread_observer()->handle();
  auto process_id = process.id();
  std::thread worker([&thread, process_id] {
    thread.started({{native_thread_id()}, process_id});
    nvtxMarkA("started");
    nvtxRangePushA("work");
    // Do work.
    nvtxRangePop();
  });
  worker.join();
}
```

```python
import os
import threading

import nvtx_example as quent  # Generated Python extension for this model.

with quent.Context() as context:
    process = context.process_observer().handle()
    process.started(identity={"native_id": os.getpid()})

    capture = context.quent_nvtx_capture_observer().handle()
    capture.initialized(process=process.id)
    thread = context.thread_observer().handle()

    def record_work():
        native_id = threading.get_native_id()
        thread.started(identity={"native_id": native_id}, process=process)
        capture.range_push(
            data={
                "domain": 0,
                "thread_id": native_id,
                "attributes": {
                    "category": 0,
                    "color": None,
                    "message": {"string": "work", "registered_handle": None},
                    "payload": None,
                },
            },
        )
        try:
            pass  # Do work.
        finally:
            capture.range_pop(data={"domain": 0, "thread_id": native_id})

    worker = threading.Thread(target=record_work)
    worker.start()
    worker.join()
```

## Capture setup

Automatic capture requires 64-bit Linux. The Rust application or the Rust bridge
behind the C++ wrapper links `quent-nvtx-events`, `quent-nvtx-bridge`, and
`nvtx-injection` with its `static-injection` feature enabled. C++ generation
adds `ScopedNvtxCapture` when the model enables NVTX.

Capture can be installed once per process. Stop and join any threads that emit
NVTX before dropping the capture to drain their accepted records.

## Full code

Run the Rust example from the repository root:

```console
pixi run cargo run -p quent-nvtx-example
```

- [Rust example][rust-source]
- [C++ capture and build setup][cpp-source]

[rust-source]: https://github.com/rapidsai/quent/tree/main/integrations/nvtx/example
[cpp-source]: https://github.com/rapidsai/quent/tree/main/experimental/vibe/codegen/cpp/test/nvtx
