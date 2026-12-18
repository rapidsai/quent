// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Backing structures for generated instrumentation libraries.
//!
//! Applications use generated libraries for model-specific instrumentation and
//! can use this crate directly for shared types, traits, and exporter
//! configuration.

#![doc = include_str!("../PERFORMANCE.md")]

#[cfg(feature = "io-collector")]
#[doc(hidden)]
pub mod collector;
mod context;
mod entity;
mod fsm_handle;
mod handle;
mod model;
mod noop;
mod observer;
mod sidecar;

#[cfg(feature = "io-collector")]
#[doc(hidden)]
pub use collector::{CollectorRouter, CollectorSink, deserialize_event, serialize_event};
pub use context::ContextInner;
pub use entity::{InstrumentedEntity, Observer};
pub use fsm_handle::{FsmEvent, FsmHandleInner, FsmState, FsmStateMismatch, FsmTransitionError};
pub use handle::{HandleError, HandleInner};
pub use model::{
    Context, InstrumentedModel, ObserverBuilder, ObserverProvider, RuntimeOptions, model_info,
};
pub use noop::Noop;
pub use observer::ObserverInner;
#[cfg(feature = "channel-per-thread-indexed")]
#[doc(hidden)]
pub use observer::indexed;
pub use sidecar::{ContextExporter, write_sidecar};

// Re-export everything the generated instrumentation code references, so a
// consumer needs only the `quent-instrumentation` dependency, selecting an
// exporter backend through its `io-*` features.
pub use quent_build_info as build_info;
pub use quent_dynamic_attributes::{
    DynamicAttribute, DynamicAttributes, DynamicList, DynamicNull, DynamicStruct, DynamicValue,
};
#[doc(hidden)]
pub use quent_events as events;
pub use quent_events::{
    AnyEntity, CombinedEventModel, EntityMarker, EntityRef, Event, EventModel, EventPayload, Schema,
};
pub use quent_io::{ExporterOptions, ExporterProvider};
#[cfg(any(feature = "io-ndjson", feature = "io-msgpack", feature = "io-postcard"))]
pub use quent_io::{FileSystemExporterOptions, FileSystemFormat};
pub use quent_time::{TimeUnixNanoSec, timestamp};
#[cfg(feature = "serde")]
#[doc(hidden)]
pub use serde;
pub use uuid::Uuid;

/// A caller-supplied typed event sink, selected via the `io-callback` feature.
#[cfg(feature = "io-callback")]
pub use quent_io_callback::EventCallback;

#[cfg(not(feature = "channel-per-thread-indexed"))]
#[doc(hidden)]
#[macro_export]
macro_rules! entity_observer {
    ($event:ty, $context:expr, $provider:expr $(, $key:ident)*) => {
        ($context).observer::<$event>($provider)
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use quent_build_info::ModelSource;
    use quent_events::{Event, EventPayload};
    use quent_io::{ExporterOptions, FileSystemExporterOptions, FileSystemFormat};
    use uuid::Uuid;

    struct TestModel;

    impl EventModel for TestModel {
        fn schema() -> &'static quent_schema::Schema {
            static SCHEMA: std::sync::LazyLock<quent_schema::Schema> =
                std::sync::LazyLock::new(|| {
                    quent_schema::builder::SchemaBuilder::try_new("Test")
                        .unwrap()
                        .build()
                        .unwrap()
                });
            &SCHEMA
        }
    }

    impl ModelSource for TestModel {
        fn package() -> &'static str {
            "quent-instrumentation"
        }
        fn source() -> quent_build_info::BuildInfo {
            quent_build_info::BuildInfo::unknown()
        }
    }

    #[derive(Debug, serde::Serialize)]
    struct TestEvent;

    impl EventPayload for TestEvent {
        const NAME: &'static str = "TestEvent";
    }

    #[test]
    fn analyzer_package_threads_and_roundtrips() {
        use quent_build_info::{BuildInfo, ModelInfo};

        struct WithAnalyzer;
        impl EventModel for WithAnalyzer {
            fn schema() -> &'static Schema {
                TestModel::schema()
            }
        }

        impl ModelSource for WithAnalyzer {
            fn package() -> &'static str {
                "quent-build-info"
            }
            fn source() -> BuildInfo {
                BuildInfo::unknown()
            }
            fn analyzer_package() -> Option<&'static str> {
                Some("quent-simulator-analyzer")
            }
        }

        // `model_info()` carries the declared analyzer package...
        let info = model_info::<WithAnalyzer>();
        assert_eq!(
            info.analyzer_package.as_deref(),
            Some("quent-simulator-analyzer")
        );
        let back: ModelInfo = serde_json::from_slice(&serde_json::to_vec(&info).unwrap()).unwrap();
        assert_eq!(info, back);

        // ...and absent by default, omitted from the serialized form.
        let none = model_info::<TestModel>();
        assert_eq!(none.analyzer_package, None);
        assert!(
            !serde_json::to_string(&none)
                .unwrap()
                .contains("analyzer_package")
        );
    }

    #[test]
    fn e2e_filesystem_export() {
        let dir = tempfile::tempdir().unwrap();
        let id = Uuid::now_v7();
        let ctx = ContextInner::try_new(id).unwrap();
        let options = ExporterOptions::FileSystem(FileSystemExporterOptions::new(
            FileSystemFormat::Ndjson,
            dir.path().to_path_buf(),
        ));
        write_sidecar(&options, id, model_info::<TestModel>());

        let context_dir = dir.path().join(id.to_string());

        {
            let observer = ctx
                .block_on(crate::entity_observer!(TestEvent, ctx, &options))
                .unwrap();
            observer.send(Event::new_now(Uuid::now_v7(), TestEvent));
            // Drop the observer to drain and flush before asserting.
        }

        let artifact = build_info::ArtifactInfo::read_sidecar(&context_dir).unwrap();
        assert_eq!(artifact.model.schema.as_ref(), Some(TestModel::schema()));
        let ndjson_files: Vec<_> = std::fs::read_dir(context_dir.join("TestEvent"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("ndjson"))
            .collect();
        assert_eq!(
            ndjson_files.len(),
            1,
            "one UUID-named ndjson batch file in the entity subdirectory"
        );
    }
}
