// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_schema::builder::SchemaBuilder;
use quent_schema::test_utils::{entity, event};
use quent_yaml::parse_from_str;

use crate::{Exporters, GenerateError, Options, emit, emit_stubs};

const FULL_MODEL: &str = include_str!("../../../../../examples/full/model.yaml");

#[test]
fn generates_browser_bundle_writer_when_enabled() {
    let schema = parse_from_str(FULL_MODEL, None).unwrap().schema;
    let options = Options {
        browser_bundle_writer: Some("browser::generate_bundle".to_owned()),
        ..Options::default()
    };

    let bridge = emit(&schema, &options).unwrap().remove(0);
    assert!(bridge.content.contains("browser::generate_bundle("));
    assert!(
        bridge
            .content
            .contains("wrap_pyfunction!(write_browser_bundle, module)")
    );
    let stubs = emit_stubs(&schema, &options).unwrap();
    assert!(
        stubs[0]
            .content
            .contains("class BrowserBundleSummary(TypedDict):")
    );
    assert!(stubs[0].content.contains("input: str | PathLike[str],"));
    assert!(stubs[0].content.contains("def write_browser_bundle("));
    assert!(stubs[0].content.contains(") -> BrowserBundleSummary: ..."));
}

#[test]
fn browser_bundle_writer_name_is_reserved_when_enabled() {
    let schema = parse_from_str(
        r#"
quent: '0.2.0'
model: collision
entities:
  write_browser_bundle: { events: { emitted: {} } }
"#,
        None,
    )
    .unwrap()
    .schema;
    assert!(emit(&schema, &Options::default()).is_ok());

    let options = Options {
        browser_bundle_writer: Some("browser::generate_bundle".to_owned()),
        ..Options::default()
    };
    assert!(matches!(
        emit(&schema, &options),
        Err(GenerateError::NameCollision { name }) if name == "write_browser_bundle"
    ));
    assert!(matches!(
        emit_stubs(&schema, &options),
        Err(GenerateError::NameCollision { name }) if name == "write_browser_bundle"
    ));
}

#[test]
fn generates_collector_server_factory_when_enabled() {
    let schema = parse_from_str(FULL_MODEL, None).unwrap().schema;
    let options = Options {
        exporters: Exporters {
            ndjson: true,
            ..Default::default()
        },
        collector_server: true,
        ..Options::default()
    };
    let bridge = emit(&schema, &options).unwrap().remove(0);
    assert!(bridge.content.contains("pub fn start_collector("));
    assert!(bridge.content.contains("Collector::start("));
    let stubs = emit_stubs(&schema, &options).unwrap();
    assert!(stubs[0].content.contains("class Collector:"));
    assert!(stubs[0].content.contains("def start_collector("));
}

#[test]
fn rejects_collector_server_without_filesystem_exporter() {
    let schema = parse_from_str(FULL_MODEL, None).unwrap().schema;
    let options = Options {
        collector_server: true,
        ..Options::default()
    };
    assert!(matches!(
        emit(&schema, &options),
        Err(GenerateError::InvalidOption {
            option: "collector_server",
            ..
        })
    ));
}

#[test]
fn generates_schema_driven_bridge_and_stubs() {
    let schema = parse_from_str(FULL_MODEL, None).unwrap().schema;
    let options = Options {
        module_name: "quent_demo".to_owned(),
        instrumentation_path: "quent_full_instrumentation".to_owned(),
        exporters: Exporters::all(),
        timestamped_methods: true,
        ..Options::default()
    };
    let bridge = emit(&schema, &options).unwrap().remove(0);
    syn::parse_file(&bridge.content).unwrap();
    assert!(bridge.content.contains("pub struct PyWorkerHandle"));
    assert!(!bridge.content.contains("pub fn start_collector("));
    assert!(bridge.content.contains("pub fn handle("));
    assert!(bridge.content.contains("pub fn declaration_at("));
    assert!(bridge.content.contains(".declaration_at(timestamp_ns,"));
    assert!(
        bridge
            .content
            .contains("Emit this event at an absolute Unix-epoch nanosecond timestamp.")
    );
    assert!(bridge.content.contains("pub struct PyThreadIdleHandle"));
    assert!(bridge.content.contains("pub struct PyThreadActiveHandle"));
    assert!(
        bridge
            .content
            .contains("pub struct PyThreadDynamicFsmHandle")
    );
    assert!(bridge.content.contains("pub fn into_dynamic("));
    assert!(bridge.content.contains("pub fn active_at("));
    assert!(bridge.content.contains(".active_at(timestamp_ns"));
    assert!(
        bridge
            .content
            .contains("must not precede this instance's previous transition")
    );
    assert!(bridge.content.contains("equal timestamps are valid"));
    assert!(bridge.content.contains("InvalidFsmTransitionError"));
    assert!(bridge.content.contains("InvalidFsmStateError"));
    assert!(bridge.content.contains("pub fn try_into_active("));
    assert!(bridge.content.contains("-> PyResult<PyThreadActiveHandle>"));
    assert!(!bridge.content.contains("enum PyThreadState"));
    assert!(!bridge.content.contains("struct PyUuid"));
    assert!(bridge.content.contains("pub fn timestamp() -> u64"));
    assert!(
        bridge
            .content
            .contains("quent_instrumentation::timestamp()")
    );
    assert!(!bridge.content.contains("pub fn active(&mut self, seq:"));
    assert!(bridge.content.contains(".declaration("));
    assert!(bridge.content.contains("PyClusterHandle"));
    assert!(
        bridge
            .content
            .contains("#[pyo3(signature = (options = None))]")
    );
    assert!(bridge.content.contains("cast::<PyMapping>()"));
    assert!(!bridge.content.contains("cast::<PyDict>()"));
    for constructor in [
        "pub fn u8(",
        "pub fn u16(",
        "pub fn u32(",
        "pub fn u64(",
        "pub fn i8(",
        "pub fn i16(",
        "pub fn i32(",
        "pub fn i64(",
        "pub fn f32(",
        "pub fn f64(",
        "pub fn string(",
        "pub fn structure(",
        "pub fn u8_list(",
        "pub fn u16_list(",
        "pub fn u32_list(",
        "pub fn u64_list(",
        "pub fn i8_list(",
        "pub fn i16_list(",
        "pub fn i32_list(",
        "pub fn i64_list(",
        "pub fn f32_list(",
        "pub fn f64_list(",
        "pub fn string_list(",
        "pub fn struct_list(",
        "pub fn list(",
    ] {
        assert!(bridge.content.contains(constructor));
    }

    let stubs = emit_stubs(&schema, &options).unwrap();
    assert!(stubs[0].content.contains("import uuid as _uuid\n"));
    assert!(stubs[0].content.contains("def now_v7() -> _uuid.UUID"));
    assert!(stubs[0].content.contains("def timestamp() -> int"));
    assert!(!stubs[0].content.contains("import uuid\n"));
    assert!(!stubs[0].content.contains("class Uuid:"));
    assert!(stubs[0].content.contains("class QuentError(Exception):"));
    assert!(
        stubs[0]
            .content
            .contains("class EventAlreadyEmittedError(QuentError):")
    );
    assert!(
        stubs[0]
            .content
            .contains("def ndjson(output_dir: str | PathLike[str]) -> ExporterOptions")
    );
    assert!(stubs[0].content.contains("class WorkerHandle:"));
    assert!(
        class_body(&stubs[0].content, "WorkerHandle")
            .contains("def declaration_at(self, timestamp_ns: int")
    );
    assert!(class_body(&stubs[0].content, "WorkerHandle").contains("def id(self) -> _uuid.UUID"));
    assert!(stubs[0].content.contains("class WorkerObserver:"));
    assert!(
        stubs[0]
            .content
            .contains("def handle(self, id: _uuid.UUID | None = None) -> WorkerHandle")
    );
    assert!(stubs[0].content.contains("class ThreadIdleHandle:"));
    assert!(stubs[0].content.contains("class ThreadDynamicFsmHandle:"));
    assert!(
        class_body(&stubs[0].content, "ThreadDynamicFsmHandle")
            .contains("def id(self) -> _uuid.UUID")
    );
    assert!(
        stubs[0]
            .content
            .contains("class InvalidFsmStateError(QuentError):")
    );
    assert!(
        stubs[0]
            .content
            .contains("def try_into_active(self) -> ThreadActiveHandle")
    );
    assert!(
        stubs[0]
            .content
            .contains("def into_dynamic(self) -> ThreadDynamicFsmHandle")
    );
    assert!(
        class_body(&stubs[0].content, "ThreadIdleHandle").contains("def id(self) -> _uuid.UUID")
    );
    assert!(
        stubs[0]
            .content
            .contains("def active(self) -> ThreadActiveHandle")
    );
    assert!(
        stubs[0]
            .content
            .contains("def active_at(self, timestamp_ns: int) -> ThreadActiveHandle")
    );
    assert!(!stubs[0].content.contains("def active(self, *, seq:"));
    assert!(
        stubs[0]
            .content
            .contains("def worker_observer(self) -> WorkerObserver")
    );
    assert!(
        stubs[0]
            .content
            .contains("cluster: ClusterHandle | _uuid.UUID")
    );
    assert!(
        stubs[0]
            .content
            .contains("class QueueUsageRefDict(TypedDict):")
    );
    assert!(
        stubs[0]
            .content
            .contains("use_queue: QueueUsageRefDict | None")
    );
    assert!(stubs[0].content.contains("details: ChecksumDict"));
    assert!(stubs[0].content.contains("data: QueueUsageDict"));
    assert!(!stubs[0].content.contains("Mapping[str, object]"));
    assert!(stubs[0].content.contains("class DynamicValue:"));
    assert!(
        stubs[0]
            .content
            .contains("def list(values: Sequence[DynamicValue]) -> DynamicValue")
    );
    assert!(stubs[0].content.contains("custom: DynamicAttributes"));
    assert!(
        stubs[0]
            .content
            .contains("options: ExporterOptions | None = None")
    );
    assert!(stubs[0].content.contains("def closed(self) -> bool"));
    assert!(!stubs[0].content.contains("def none()"));

    let initial_thread = class_body(&stubs[0].content, "ThreadHandle");
    assert!(initial_thread.contains("def idle(self"));
    assert!(!initial_thread.contains("def active(self"));
    let idle_thread = class_body(&stubs[0].content, "ThreadIdleHandle");
    assert!(idle_thread.contains("def active(self) -> ThreadActiveHandle"));
    assert!(idle_thread.contains("def exit(self) -> ThreadExitHandle"));
    assert!(!idle_thread.contains("def idle(self"));
}

fn class_body<'a>(stubs: &'a str, name: &str) -> &'a str {
    stubs
        .split_once(&format!("class {name}:"))
        .unwrap()
        .1
        .split("\nclass ")
        .next()
        .unwrap()
}

#[test]
fn defaults_to_noop_exporter_only() {
    let schema = parse_from_str(FULL_MODEL, None).unwrap().schema;
    let bridge = emit(&schema, &Options::default()).unwrap().remove(0);
    let stubs = emit_stubs(&schema, &Options::default()).unwrap();
    assert!(!bridge.content.contains("quent_io::"));
    assert!(!stubs[0].content.contains("def ndjson"));
}

#[test]
fn rejects_nested_options() {
    let schema = parse_from_str(
        r#"
quent: '0.2.0'
model: nested
entities:
  Server:
    events:
      emitted:
        attributes:
          - value: { option: { option: u32 } }
"#,
        None,
    )
    .unwrap()
    .schema;
    assert!(matches!(
        emit(&schema, &Options::default()),
        Err(GenerateError::UnsupportedType { .. })
    ));
    assert!(matches!(
        emit_stubs(&schema, &Options::default()),
        Err(GenerateError::UnsupportedType { .. })
    ));
}

#[test]
fn rejects_generated_name_collisions() {
    for schema in [
        r#"
quent: '0.2.0'
model: collision
records:
  Typed: { fields: [{ value: u32 }] }
entities:
  Server: { events: { emitted: {} } }
"#,
        r#"
quent: '0.2.0'
model: collision
entities:
  Server: { events: { id: {} } }
"#,
        r#"
quent: '0.2.0'
model: collision
entities:
  fooBar: { events: { emitted: {} } }
  foo_bar: { events: { emitted: {} } }
"#,
    ] {
        let schema = parse_from_str(schema, None).unwrap().schema;
        assert!(matches!(
            emit(&schema, &Options::default()),
            Err(GenerateError::NameCollision { .. })
        ));
    }
}

#[test]
fn rejects_timestamped_method_name_collisions() {
    for (schema, expected) in [
        (
            r#"
quent: '0.2.0'
model: collision
entities:
  Server: { events: { started: {}, started_at: {} } }
"#,
            "started_at",
        ),
        (
            r#"
quent: '0.2.0'
model: collision
entities:
  Server: { events: { started: { attributes: [{ timestamp_ns: u64 }] } } }
"#,
            "timestamp_ns",
        ),
        (
            r#"
quent: '0.2.0'
model: collision
fsms:
  Job:
    states:
      try_into_b: { initial: true, to: [b_at] }
      b_at: {}
"#,
            "try_into_b_at",
        ),
    ] {
        let schema = parse_from_str(schema, None).unwrap().schema;
        assert!(emit(&schema, &Options::default()).is_ok());
        assert!(matches!(
            emit(&schema, &timestamped()),
            Err(GenerateError::NameCollision { name }) if name == expected
        ));
    }
}

fn timestamped() -> Options {
    Options {
        timestamped_methods: true,
        ..Options::default()
    }
}

#[test]
fn timestamped_methods_are_opt_in() {
    let schema = parse_from_str(FULL_MODEL, None).unwrap().schema;
    let bridge = emit(&schema, &Options::default()).unwrap().remove(0);
    syn::parse_file(&bridge.content).unwrap();
    assert!(bridge.content.contains("pub fn declaration("));
    assert!(bridge.content.contains("pub fn active("));
    assert!(!bridge.content.contains("_at("));
    assert!(!bridge.content.contains("timestamp_ns"));

    let stubs = emit_stubs(&schema, &Options::default()).unwrap();
    assert!(stubs[0].content.contains("def declaration("));
    assert!(!stubs[0].content.contains("_at("));
    assert!(!stubs[0].content.contains("timestamp_ns"));
}

#[test]
fn timestamped_methods_of_keyword_events_need_no_escaping() {
    let schema = parse_from_str(
        r#"
quent: '0.2.0'
model: keywords
entities:
  Server: { events: { from: { attributes: [{ value: u32 }] } } }
fsms:
  Job:
    states:
      return: { initial: true, to: [pass] }
      pass: {}
"#,
        None,
    )
    .unwrap()
    .schema;
    let bridge = emit(&schema, &timestamped()).unwrap().remove(0);
    syn::parse_file(&bridge.content).unwrap();
    let content = bridge.content.split_whitespace().collect::<String>();
    assert!(content.contains("pubfnfrom_(&mutself,value:&Bound<'_,PyAny>)"));
    assert!(content.contains("pubfnfrom_at(&mutself,timestamp_ns:u64,value:&Bound<'_,PyAny>"));
    assert!(content.contains(".from_at(timestamp_ns,value)"));
    assert!(content.contains("pubfnreturn_at(&mutself,timestamp_ns:u64)"));
    assert!(content.contains(".return_at(timestamp_ns)"));
    assert!(content.contains(".r#return()"));
    assert!(!content.contains("__at"));

    let stubs = emit_stubs(&schema, &timestamped()).unwrap();
    let server = class_body(&stubs[0].content, "ServerHandle");
    assert!(server.contains("def from_(self, *, value: int) -> None"));
    assert!(server.contains("def from_at(self, timestamp_ns: int, *, value: int) -> None"));
    assert!(
        class_body(&stubs[0].content, "JobHandle")
            .contains("def return_at(self, timestamp_ns: int)")
    );
    assert!(!stubs[0].content.contains("__at"));
}

#[test]
fn event_methods_and_timestamped_counterparts_share_one_helper() {
    let schema = parse_from_str(FULL_MODEL, None).unwrap().schema;
    let bridge = emit(&schema, &timestamped()).unwrap().remove(0);
    let content = bridge.content.split_whitespace().collect::<String>();
    for (method, helper, args) in [
        ("declaration", "_emit_declaration", "instance_name"),
        ("recorded", "_emit_recorded", "message,source,worker"),
        ("idle", "_emit_idle", "worker"),
        ("running", "_emit_running", ""),
    ] {
        let separator = if args.is_empty() { "" } else { "," };
        assert!(
            content.contains(&format!("fn{helper}(")),
            "missing {helper}"
        );
        assert!(content.contains(&format!("pubfn{method}(")));
        assert!(content.contains(&format!("self.{helper}(None{separator}{args})")));
        assert!(content.contains(&format!("pubfn{method}_at(")));
        assert!(
            content.contains(&format!(
                "self.{helper}(Some(timestamp_ns){separator}{args})"
            )),
            "{method}_at does not delegate to {helper}"
        );
    }
    assert!(content.contains("timestamp_ns:Option<u64>"));
    assert!(content.contains("Some(timestamp_ns)=>inner.running_at(timestamp_ns),"));
    assert!(content.contains("None=>inner.running(),"));
    assert!(content.contains("#[pyo3(signature=(timestamp_ns,*,instance_name))]"));
}

#[test]
fn rejects_invalid_module_names() {
    let schema = parse_from_str(FULL_MODEL, None).unwrap().schema;
    for module_name in ["", "bad-name", "package.class"] {
        assert!(matches!(
            emit(
                &schema,
                &Options {
                    module_name: module_name.to_owned(),
                    ..Options::default()
                }
            ),
            Err(GenerateError::InvalidOption { .. })
        ));
    }
}

#[test]
fn has_no_model_crate_in_dependency_source() {
    let manifest = include_str!("../Cargo.toml");
    assert!(!manifest.contains("quent-model"));
}

#[test]
fn preserves_schema_namespaces_in_exported_names() {
    let schema = SchemaBuilder::try_new("Namespaced")
        .unwrap()
        .with_entity(entity("Api::Request", [event("sent", [])]))
        .build()
        .unwrap();
    let options = Options {
        instrumentation_path: "instrumentation::namespaced".to_owned(),
        ..Options::default()
    };
    let bridge = emit(&schema, &options).unwrap().remove(0);
    assert!(bridge.content.contains("pub struct PyApiRequestHandle"));
    assert!(bridge.content.contains("pub fn api_request_observer"));
    assert!(
        bridge
            .content
            .contains("instrumentation::namespaced::api::Request")
    );
}

#[test]
fn stub_event_arguments_match_bridge_identifiers() {
    let schema = parse_from_str(
        r#"
quent: '0.2.0'
model: keywords
entities:
  Worker:
    events:
      reported:
        attributes:
          - self: { type: u64, doc: The reporting worker. }
          - crate: u64
          - super: u64
          - type: u64
          - from: u64
"#,
        None,
    )
    .unwrap()
    .schema;
    let options = timestamped();
    let bridge = emit(&schema, &options).unwrap().remove(0);
    let content = bridge.content.split_whitespace().collect::<String>();
    assert!(content.contains("signature=(*,self_,crate_,super_,r#type,from_)"));

    let stubs = emit_stubs(&schema, &options).unwrap();
    let worker = class_body(&stubs[0].content, "WorkerHandle");
    let fields = "self_: int, crate_: int, super_: int, type: int, from_: int";
    assert!(
        worker.contains(&format!("def reported(self, *, {fields}) -> None")),
        "{worker}"
    );
    assert!(
        worker.contains(&format!(
            "def reported_at(self, timestamp_ns: int, *, {fields}) -> None"
        )),
        "{worker}"
    );
    assert!(
        worker.contains("Args:\n            self_: The reporting worker."),
        "{worker}"
    );
}

#[test]
fn rejects_event_arguments_with_same_bridge_identifier() {
    let schema = parse_from_str(
        r#"
quent: '0.2.0'
model: collision
entities:
  Worker:
    events:
      reported:
        attributes:
          - crate: u64
          - crate_: u64
"#,
        None,
    )
    .unwrap()
    .schema;
    assert!(matches!(
        emit(&schema, &Options::default()),
        Err(GenerateError::NameCollision { name }) if name == "crate_"
    ));
}

fn python_stubs(model: &str, options: &Options) -> String {
    let schema = parse_from_str(model, None).unwrap().schema;
    emit_stubs(&schema, options)
        .unwrap()
        .into_iter()
        .find(|file| file.name.ends_with(".pyi"))
        .unwrap()
        .content
}

#[test]
fn documents_schema_docs_in_python_stubs() {
    let model = r#"quent: '0.2.0'
model: Test
doc: The test model.
records:
  Task:
    doc: A task.
    fields:
      - id: { type: string, doc: The task identifier. }
  Empty:
    doc: A marker with no fields.
entities:
  Worker:
    doc: A worker.
    events:
      finished:
        doc: |-
          Reports a completed task.
          Includes the task identifier.
        attributes:
          - task: { type: Task, doc: Identifies the task. }
      started: { doc: "  " }
"#;
    let content = python_stubs(model, &Options::default());
    assert!(
        content.starts_with(
            "# Generated by quent-schema-codegen-python. Do not edit.\n\"\"\"The test model.\"\"\"\n"
        ),
        "{content}"
    );
    assert!(content.contains(
        "class TaskDict(TypedDict):\n    \"\"\"A task.\"\"\"\n    id: str\n    \"\"\"The task identifier.\"\"\"\n"
    ));
    assert!(
        content.contains("class EmptyDict(TypedDict):\n    \"\"\"A marker with no fields.\"\"\"\n")
    );
    assert!(!content.contains("class EmptyDict(TypedDict):\n    pass\n"));
    assert!(content.contains(
        "class WorkerObserver:\n    \"\"\"A worker.\n\n    Creates handles for `Worker` entities.\n    \"\"\"\n"
    ));
    assert!(content.contains(
        "class WorkerHandle:\n    \"\"\"A worker.\n\n    Emits events for one `Worker` entity.\n    \"\"\"\n"
    ));
    assert!(content.contains(
        "    def finished(self, *, task: TaskDict) -> None:\n        \"\"\"Reports a completed task.\n        Includes the task identifier.\n\n        Args:\n            task: Identifies the task.\n        \"\"\"\n        ...\n"
    ));
    assert!(content.contains("def started(self) -> None: ...\n"));
    assert!(!content.contains("\"\"\"\"\"\""));

    let timestamped_stubs = python_stubs(model, &timestamped());
    assert!(timestamped_stubs.contains(
        "    def finished_at(self, timestamp_ns: int, *, task: TaskDict) -> None:\n        \"\"\"Reports a completed task.\n        Includes the task identifier.\n\n        Args:\n            task: Identifies the task.\n        \"\"\"\n        ...\n"
    ));
}

#[test]
fn omits_docstrings_when_schema_has_no_docs() {
    let content = python_stubs(
        r#"quent: '0.2.0'
model: Test
records:
  Task:
    fields:
      - id: string
  Empty: {}
entities:
  Worker:
    events:
      started: {}
"#,
        &Options::default(),
    );
    assert!(content.starts_with(
        "# Generated by quent-schema-codegen-python. Do not edit.\nfrom __future__ import annotations\n"
    ));
    assert!(content.contains("class TaskDict(TypedDict):\n    id: str\n"));
    assert!(content.contains("class EmptyDict(TypedDict):\n    pass\n"));
    assert!(content.contains(
        "class WorkerObserver:\n    \"\"\"Creates handles for `Worker` entities.\"\"\"\n    def handle(self, id: _uuid.UUID | None = None) -> WorkerHandle: ...\n"
    ));
    assert!(content.contains("def started(self) -> None: ...\n"));
}

#[test]
fn sanitizes_python_stub_docs() {
    let content = python_stubs(
        r#"quent: '0.2.0'
model: Test
records:
  Hi:
    doc: 'Say "hi"'
  Path:
    doc: 'bad \x1 and \u12 and \n end'
entities:
  Worker:
    doc: "Reads logs \"\"\" here.\r\nSplit line \u202e\u0007end.  \n \nLast."
    events:
      started: { doc: "  " }
"#,
        &Options::default(),
    );
    assert!(
        content.contains(
            "class WorkerObserver:\n    \"\"\"Reads logs \\\"\\\"\\\" here.\n    Split line end.\n\n    Last.\n\n    Creates handles for `Worker` entities.\n    \"\"\"\n"
        ),
        "{content}"
    );
    assert!(!content.contains('\u{202e}'));
    assert!(!content.contains('\u{0007}'));
    assert!(content.contains("def started(self) -> None: ...\n"));
    assert!(!content.contains("\"\"\"\"\"\""));
    assert!(
        content.contains("class HiDict(TypedDict):\n    \"\"\"Say \\\"hi\\\"\"\"\"\n"),
        "{content}"
    );
    assert!(
        content.contains(
            "class PathDict(TypedDict):\n    \"\"\"bad \\\\x1 and \\\\u12 and \\\\n end\"\"\"\n"
        ),
        "{content}"
    );
}

#[test]
fn escapes_every_quote_in_python_stub_docs() {
    let content = python_stubs(
        r#"quent: '0.2.0'
model: Test
records:
  Example:
    doc: 'Example: x = """hi"""'
"#,
        &Options::default(),
    );
    assert!(
        content.contains(r#"    """Example: x = \"\"\"hi\"\"\""""#),
        "{content}"
    );
}

#[test]
fn indents_multi_line_attribute_docs_under_args() {
    let content = python_stubs(
        r#"quent: '0.2.0'
model: Test
entities:
  Worker:
    events:
      finished:
        attributes:
          - first: { type: string, doc: "A multi\nline doc." }
          - second: { type: string, doc: Another. }
"#,
        &Options::default(),
    );
    assert!(
        content.contains(
            "        \"\"\"Args:\n            first: A multi\n                line doc.\n            second: Another.\n        \"\"\"\n"
        ),
        "{content}"
    );
}

#[test]
fn fsm_stub_omits_sequence_from_parameters_and_docs() {
    let content = python_stubs(
        r#"quent: '0.2.0'
model: Test
fsms:
  Task:
    states:
      queued:
        initial: true
        attributes:
          - priority: { type: u8, doc: The task priority. }
        to: [done]
      done: {}
"#,
        &Options::default(),
    );
    assert!(
        content.contains(
            "    def queued(self, *, priority: int) -> TaskQueuedHandle:\n        \"\"\"Args:\n            priority: The task priority.\n        \"\"\"\n"
        ),
        "{content}"
    );
    assert!(!content.contains("seq:"), "{content}");
}

#[test]
fn metric_stub_documents_unit_without_yaml_docs() {
    let content = python_stubs(
        r#"quent: '0.2.0'
model: Test
metrics:
  QueueDepth:
    type: u64
    unit: '{item}'
    samples:
      observed: {}
"#,
        &Options::default(),
    );
    assert!(
        content.contains(
            "    def observed(self, *, value: int) -> None:\n        \"\"\"Args:\n            value: Sample value measured in `{item}`.\n        \"\"\"\n"
        ),
        "{content}"
    );
}
