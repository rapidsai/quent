// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Build-time provenance written alongside exported artifacts.
//!
//! * [`BuildInfo`] — git provenance. The [`quent`] framework's info is captured
//!   by this crate's `build.rs`; a downstream crate captures its own by calling
//!   [`emit_source`] from its `build.rs`. Each field is optional so absent
//!   provenance stays distinguishable from a real value.
//! * [`ModelInfo`] — the model's identity, source provenance, and
//!   schema.
//! * [`ArtifactInfo`] combines the Quent build information and model information.
//!   A context using a filesystem exporter writes it to `model.qmi` in the
//!   context directory. Tools such as `quent-open` use the recorded provenance
//!   to locate and check out the producer's source.
//!
//! Filesystem exporters use the same `model.qmi` sidecar format regardless of
//! the event format.

#[cfg(feature = "sidecar")]
use std::path::Path;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use quent_schema::Schema;

mod git;

/// File name of the provenance sidecar written into a context directory.
pub const SIDECAR_FILE_NAME: &str = "model.qmi";

/// Git provenance of a repository, captured at build time. Every field except
/// [`version`](Self::version) is optional and omitted from the serialized
/// sidecar when unknown.
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildInfo {
    /// Cargo package version.
    pub version: String,
    /// Full commit hash.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub commit: Option<String>,
    /// Branch name.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub branch: Option<String>,
    /// Whether the working tree had uncommitted changes at build time.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub dirty: Option<bool>,
    /// `origin` remote URL, with any embedded userinfo stripped.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub remote: Option<String>,
    /// Commit timestamp (RFC 3339).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub built_at: Option<String>,
}

/// Identity, source provenance, and schema of the producing model.
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelInfo {
    /// Model name (e.g. `"Simulator"`).
    pub name: String,
    /// Cargo package defining the model (e.g. `"quent-simulator-instrumentation"`).
    pub package: String,
    /// Git provenance of the crate defining the model.
    pub source: BuildInfo,
    /// Cargo package providing this model's `QuentViewer` entry (shares the
    /// model's [`source`](Self::source) git); `None` if the model didn't declare one.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub analyzer_package: Option<String>,
    /// Complete schema of the producing model, when recorded.
    ///
    /// It can be used to:
    ///
    /// - Inspect the model without the producer's source repository or viewer.
    /// - In that situation, interpret event payloads in formats that are not
    ///   self-describing, such as Postcard.
    /// - Detect schema mismatches before decoding event data.
    ///
    /// When investigating event decoding errors where versions, commit hashes,
    /// and schemas match, also check [`model.source.dirty`](BuildInfo::dirty).
    /// Changes to the YAML parser, code generation crates, exporters or
    /// importers may still explain decoding differences.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub schema: Option<Schema>,
}

impl BuildInfo {
    /// A [`BuildInfo`] with no provenance, for placeholders where the source is
    /// genuinely unknown.
    pub fn unknown() -> Self {
        Self {
            version: "unknown".to_string(),
            commit: None,
            branch: None,
            dirty: None,
            remote: None,
            built_at: None,
        }
    }
}

impl std::fmt::Display for BuildInfo {
    /// One-line summary of every known field: `version` first, then the commit
    /// (with branch and a `dirty` marker), the remote, and the build time, each
    /// omitted when absent.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.version)?;
        if let Some(commit) = &self.commit {
            write!(f, " ({commit}")?;
            if let Some(branch) = &self.branch {
                write!(f, " on {branch}")?;
            }
            if self.dirty == Some(true) {
                write!(f, ", dirty")?;
            }
            write!(f, ")")?;
        }
        if let Some(remote) = &self.remote {
            write!(f, " from {remote}")?;
        }
        if let Some(built_at) = &self.built_at {
            write!(f, " built {built_at}")?;
        }
        Ok(())
    }
}

impl ModelInfo {
    /// A [`ModelInfo`] with no provenance, for placeholders (e.g. tests) where
    /// the model identity is irrelevant.
    pub fn unknown() -> Self {
        Self {
            name: "unknown".to_string(),
            package: "unknown".to_string(),
            source: BuildInfo::unknown(),
            analyzer_package: None,
            schema: None,
        }
    }
}

/// The provenance written into the `model.qmi` sidecar of each context directory.
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactInfo {
    /// Build info of the quent framework.
    pub quent: BuildInfo,
    /// Identity and source of the model that produced the artifact.
    pub model: ModelInfo,
}

impl ArtifactInfo {
    /// Construct an [`ArtifactInfo`] pairing the [`quent`] framework build info
    /// with a [`ModelInfo`].
    pub fn new(model: ModelInfo) -> Self {
        Self {
            quent: quent(),
            model,
        }
    }

    /// Write this provenance as the [`SIDECAR_FILE_NAME`] sidecar (pretty JSON)
    /// in `dir`. JSON is used so the sidecar is self-describing and readable
    /// regardless of the artifact serialization format.
    ///
    /// The write is atomic: the JSON goes to a temp file in `dir` that is then
    /// renamed over the final name, so a reader never observes a partial or
    /// torn sidecar.
    #[cfg(feature = "sidecar")]
    pub fn write_sidecar(&self, dir: &Path) -> std::io::Result<()> {
        let json = serde_json::to_vec_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let tmp = dir.join(format!(".{SIDECAR_FILE_NAME}.tmp"));
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, dir.join(SIDECAR_FILE_NAME))
    }

    /// Read the [`SIDECAR_FILE_NAME`] sidecar from `dir` and parse it. The
    /// inverse of [`write_sidecar`](Self::write_sidecar): a missing sidecar
    /// surfaces as [`std::io::ErrorKind::NotFound`], a malformed one as
    /// [`std::io::ErrorKind::InvalidData`].
    #[cfg(feature = "sidecar")]
    pub fn read_sidecar(dir: &Path) -> std::io::Result<Self> {
        let bytes = std::fs::read(dir.join(SIDECAR_FILE_NAME))?;
        serde_json::from_slice(&bytes)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }
}

/// Build info for the quent framework itself, captured by this crate's `build.rs`.
pub fn quent() -> BuildInfo {
    BuildInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        commit: option_env!("QUENT_BUILD_COMMIT").map(str::to_string),
        branch: option_env!("QUENT_BUILD_BRANCH").map(str::to_string),
        dirty: option_env!("QUENT_BUILD_DIRTY").map(|v| v == "true"),
        remote: option_env!("QUENT_BUILD_REMOTE").map(str::to_string),
        built_at: option_env!("QUENT_BUILD_BUILT_AT").map(str::to_string),
    }
}

/// Build a model's source [`BuildInfo`] from `QUENT_SOURCE_*` values captured by
/// [`emit_source`], falling back to [`quent`] when they are absent.
///
/// `version` is the model crate's own version (`env!("CARGO_PKG_VERSION")` at the
/// call site) — not this crate's. Pass the results of `option_env!("QUENT_SOURCE_*")`.
/// When a downstream crate has not opted in via [`emit_source`] the values are
/// `None` and the model is assumed to live in the quent repository (the in-repo
/// case), so the [`quent`] build info is used.
pub fn source_or_quent(
    version: &str,
    remote: Option<&str>,
    commit: Option<&str>,
    branch: Option<&str>,
    dirty: Option<&str>,
    built_at: Option<&str>,
) -> BuildInfo {
    match (remote, commit) {
        (Some(remote), Some(commit)) => BuildInfo {
            version: version.to_string(),
            commit: Some(commit.to_string()),
            branch: branch.map(str::to_string),
            dirty: dirty.map(|v| v == "true"),
            remote: Some(remote.to_string()),
            built_at: built_at.map(str::to_string),
        },
        _ => quent(),
    }
}

/// Provenance of the crate that defines a model: the cargo package it belongs
/// to and the git origin it was built from.
///
/// Each model carries its own implementation, so the recorded package and
/// source git describe the defining crate — which may live outside the quent
/// repository.
pub trait ModelSource {
    /// Cargo package of the crate defining the model (`env!("CARGO_PKG_NAME")`).
    fn package() -> &'static str;
    /// Git provenance of the crate defining the model.
    fn source() -> BuildInfo;
    /// Cargo package providing this model's `QuentViewer` entry, if any.
    /// It shares the model's [`source`](Self::source) git provenance.
    fn analyzer_package() -> Option<&'static str> {
        None
    }
}

/// Call from a downstream crate's `build.rs` to capture that crate's repository
/// git into `QUENT_SOURCE_*` env vars. The `model!`/`instrumentation!` macros
/// read them via `option_env!`, so the values bake into the downstream crate.
///
/// Requires a `build-dependencies` entry on `quent-build-info` and that the
/// `build.rs` lives in the same package that invokes the macros.
pub fn emit_source() {
    let manifest_dir = std::env::var_os("CARGO_MANIFEST_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    git::emit("QUENT_SOURCE", &manifest_dir);
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use super::*;

    #[test]
    fn unknown_build_info_omits_absent_fields() {
        // Only `version` is non-optional, so absent provenance serializes to a
        // single key rather than a string of `"unknown"` sentinels.
        let json = serde_json::to_string(&BuildInfo::unknown()).unwrap();
        assert_eq!(json, r#"{"version":"unknown"}"#);
    }

    #[test]
    fn artifact_info_roundtrips() {
        let info = ArtifactInfo::new(ModelInfo::unknown());
        let bytes = serde_json::to_vec(&info).unwrap();
        let back: ArtifactInfo = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(info, back);
    }

    #[test]
    fn model_info_accepts_legacy_type_path() {
        let info: ModelInfo = serde_json::from_value(serde_json::json!({
            "name": "Test",
            "package": "quent-test",
            "type_path": "quent_test::TestEvent",
            "source": { "version": "0.1.0" }
        }))
        .unwrap();
        assert_eq!(info.name, "Test");
        assert_eq!(info.package, "quent-test");
        assert!(info.schema.is_none());
    }

    #[test]
    #[cfg(feature = "sidecar")]
    fn reads_recorded_sidecar_with_schema() {
        use quent_schema::{
            DataType,
            test_utils::{entity, event, field, record, record_type, schema},
        };

        let expected = schema(
            "Demo",
            [entity(
                "Worker",
                [event("started", [field("job", record_type("Job"))])],
            )],
            [record("Job", [field("id", DataType::U64)])],
        );
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/with-schema");
        let artifact = ArtifactInfo::read_sidecar(&dir).unwrap();
        assert_eq!(artifact.model.schema, Some(expected));
    }

    #[test]
    #[cfg(feature = "sidecar")]
    fn write_sidecar_is_atomic_and_named() {
        use quent_schema::{
            DataType,
            test_utils::{entity, event, field, schema},
        };

        let output = tempfile::tempdir().unwrap();
        let dir = output.path();

        // Exercise the deepest field type accepted by the event generator.
        let mut ty = DataType::U8;
        for _ in 0..42 {
            ty = DataType::EntityRef {
                data: Some(Box::new(ty)),
                annotations: Default::default(),
            };
        }
        let model = schema(
            "NestedReferences",
            [entity("Node", [event("linked", [field("target", ty)])])],
            [],
        );
        let info = ArtifactInfo::new(ModelInfo {
            schema: Some(model),
            ..ModelInfo::unknown()
        });
        info.write_sidecar(dir).unwrap();

        assert!(dir.join(SIDECAR_FILE_NAME).is_file());
        // The temp file used for the atomic rename must not linger.
        assert!(!dir.join(format!(".{SIDECAR_FILE_NAME}.tmp")).exists());

        // The sidecar reads back to an equal value.
        assert_eq!(ArtifactInfo::read_sidecar(dir).unwrap(), info);
    }
}
