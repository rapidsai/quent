# Experimental schema binding generators

This isolated Cargo workspace generates CXX and PyO3 bindings directly from a
`quent_schema::Schema`.

```sh
pixi run cargo test \
  --manifest-path experimental/vibe/codegen/Cargo.toml --workspace
pixi run maturin develop --uv \
  -m experimental/vibe/codegen/python/test/bridge/Cargo.toml
pixi run pytest experimental/vibe/codegen/python/test
```

The C++ and Python examples use matching directory names:

- `example/full` uses the
  [full model](../../../examples/full/model.yaml), also
  used by the generator tests.
- `example/readme` uses the
  [top-level README model](../../../examples/readme/model.yaml) and its
  generated Rust instrumentation.
- `example/simple` uses the
  [connection server model](../../../examples/simple/model.yaml).

## Record and analyze a trace

Run the commands from the repository root. The Simple and Full producers write
NDJSON to `./events` and print the context UUID.

### C++ on Linux

```bash
example=full # or simple
bridge=$example
features=()
if [ "$example" = full ]; then
  bridge=demo
  features=(--features standalone)
fi

codegen=experimental/vibe/codegen
target_dir="${CARGO_TARGET_DIR:-$codegen/target}"
pixi run cargo build --manifest-path "$codegen/Cargo.toml" \
  --target-dir "$target_dir" --locked -p "quent-${bridge}-cpp-bridge" \
  "${features[@]}"
library="$target_dir/debug/libquent_${bridge}_cpp_bridge.a"
producer="$target_dir/quent-${example}-cpp"
pixi run c++ -Wl,--whole-archive "$library" -Wl,--no-whole-archive \
  -ldl -lpthread -lm -lrt -lutil -o "$producer"
context_id=$("$producer")
```

### Python

```sh
example=full # or simple
example_dir="experimental/vibe/codegen/python/example/$example"
pixi run maturin develop --uv -m "$example_dir/bridge/Cargo.toml"
context_id=$(pixi run python "$example_dir/main.py")
```

### Analyze the recorded events

After running either producer, pass its context UUID to the matching analyzer.

```sh
pixi run cargo run --manifest-path examples/Cargo.toml \
  -p "quent-${example}-analysis" -- events "$context_id"
```

### Record and analyze a Full trace with Rust

```sh
context_id=$(pixi run cargo run --manifest-path examples/Cargo.toml \
  -p quent-full-instrumentation)
pixi run cargo run --manifest-path examples/Cargo.toml \
  -p quent-full-analysis -- events "$context_id"
```

## Tutorial examples

The examples under `cpp/example/tutorial` and `python/example/tutorial` mirror
every tutorial in `crates/yaml/examples`. Each tutorial is independently
buildable and reads its canonical `model.yaml` from the YAML crate; schemas are
not copied into the language-specific examples.

## Git dependencies

An external project can consume either generator directly from the Quent Git
repository even though this is a nested workspace. Pin all Quent build
dependencies to one revision so they use the same `Schema` package identity:

```toml
[build-dependencies]
quent-schema-codegen-cpp = {
  git = "https://github.com/rapidsai/quent.git",
  rev = "<commit>",
}
quent-yaml = {
  git = "https://github.com/rapidsai/quent.git",
  rev = "<commit>",
}
```

The generator crates also re-export `quent_schema` for callers that construct
schemas directly. Git dependencies are supported despite `publish = false`;
these experimental crates are not published to crates.io.

## Generated bridge dependencies

A CXX bridge crate directly depends on `cxx`, the generated instrumentation
crate, `quent-instrumentation`, and `quent-dynamic-attributes`. A PyO3 bridge
uses the same dependencies with `pyo3` in place of `cxx`. Add `quent-io` only
when generating exporter constructors.

Exporter constructors are opt-in. Enable the corresponding
`quent-instrumentation` feature for each selected constructor:

| Generator option | Cargo feature |
| --- | --- |
| `ndjson` | `io-ndjson` |
| `msgpack` | `io-msgpack` |
| `postcard` | `io-postcard` |
| `collector` | `io-collector` |

These exporters also require instrumentation generated with
`quent_instrumentation_build::Options::serde`. The default generator options
expose only the no-op exporter and require none of these features.

The Rust dependency paths are configurable through each generator's `Options`
for projects that rename Cargo dependencies.
