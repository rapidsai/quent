// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Browser-hosted API facade for the simulator analyzer.

use quent_query_engine_browser::{BrowserError, BrowserService, BundleIdentity};
use quent_simulator_analyzer::SimulatorUiAnalyzer;
use quent_simulator_store::SimulatorEvent;

/// Browser-bundle model name shared by the producer and analyzer.
pub const MODEL_NAME: &str = "quent-simulator";

/// SHA-256 digest of the simulator schema that this build can decode.
pub const SCHEMA_DIGEST: &str = env!("QUENT_SIMULATOR_SCHEMA_DIGEST");

const IDENTITY: BundleIdentity<'static> = BundleIdentity {
    model_name: MODEL_NAME,
    schema_digest: SCHEMA_DIGEST,
};

fn load_browser_service(bytes: &[u8]) -> Result<BrowserService<SimulatorUiAnalyzer>, BrowserError> {
    quent_query_engine_browser::load_browser_service(bytes, &IDENTITY, |event| {
        matches!(event.data, SimulatorEvent::Engine(_)).then_some(event.id)
    })
}

quent_query_engine_browser::export_wasm_browser_server!(SimulatorUiAnalyzer, load_browser_service);

#[cfg(test)]
mod tests {
    use quent_browser_bundle::{Capabilities, FORMAT_VERSION, Metadata, POSTCARD_CODEC};
    use uuid::Uuid;

    use super::*;

    fn bundle_with_digest(schema_digest: &str) -> Vec<u8> {
        quent_browser_bundle::encode(
            &Metadata {
                format_version: FORMAT_VERSION,
                model_name: MODEL_NAME.into(),
                schema_digest: schema_digest.into(),
                model_provenance: None,
                analyzer_revision: "test".into(),
                quent_revision: "test".into(),
                codec: POSTCARD_CODEC.to_string(),
                engine_id: Uuid::nil(),
                context_ids: vec![],
                capabilities: Capabilities::default(),
            },
            // Not a valid event list: a digest mismatch must be reported before decoding.
            b"\xff\xff\xff",
        )
        .unwrap()
    }

    #[test]
    fn rejects_schema_digest_mismatch_before_decoding_events() {
        let error = load_browser_service(&bundle_with_digest("some-other-schema"))
            .err()
            .unwrap();
        assert_eq!(error.code(), "incompatible-bundle");
        assert!(error.to_string().contains("schema mismatch"), "{error}");
    }

    #[test]
    fn accepts_matching_schema_digest_and_proceeds_to_decoding() {
        let error = load_browser_service(&bundle_with_digest(SCHEMA_DIGEST))
            .err()
            .unwrap();
        assert_eq!(error.code(), "invalid-bundle");
        assert!(
            error
                .to_string()
                .contains("unable to decode quent-simulator events"),
            "{error}"
        );
    }
}
