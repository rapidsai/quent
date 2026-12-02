// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Shared validation and decoding of browser bundles.

use std::collections::HashSet;

use quent_events::Event;
use quent_query_engine_analyzer::ui::UiAnalyzer;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::{BrowserError, BrowserService};

/// Event codec of the payloads this loader decodes.
const POSTCARD_CODEC: &str = "postcard";

/// The model and schema an analyzer build can decode.
#[derive(Debug, Clone, Copy)]
pub struct BundleIdentity<'a> {
    /// Model name recorded in bundle metadata.
    pub model_name: &'a str,
    /// `sha256:<hex>` digest of the schema the analyzer was compiled from.
    pub schema_digest: &'a str,
}

impl<'a> BundleIdentity<'a> {
    pub const fn new(model_name: &'a str, schema_digest: &'a str) -> Self {
        Self {
            model_name,
            schema_digest,
        }
    }
}

/// The validated contents of a browser bundle.
#[derive(Debug)]
struct DecodedBundle<E> {
    /// The sole engine ID reported by `engine_id_of`, which matches the bundle metadata.
    ///
    /// Events for which `engine_id_of` returns `None` are not checked for engine ownership.
    pub engine_id: Uuid,
    /// Contexts that contributed events, as recorded in the bundle metadata.
    pub context_ids: Vec<Uuid>,
    /// Events in the order they were stored.
    pub events: Vec<Event<E>>,
}

impl From<quent_browser_bundle::Error> for BrowserError {
    fn from(error: quent_browser_bundle::Error) -> Self {
        use quent_browser_bundle::Error;

        let message = format!("unable to decode browser bundle: {error}");
        match error {
            Error::UnsupportedVersion(_) => Self::incompatible_bundle(message),
            Error::Io(_) => Self::failure(message),
            Error::Truncated
            | Error::InvalidMagic
            | Error::LengthOverflow
            | Error::InvalidLength
            | Error::Checksum
            | Error::Metadata(_) => Self::invalid_bundle(message),
        }
    }
}

/// Decode a browser bundle and check that this build can interpret it.
///
/// The model name, event codec and schema digest are checked before any events are decoded, so a
/// bundle from another model or schema fails with an `incompatible-bundle` error instead of
/// an event decoding error. `engine_id_of` returns the engine ID for identity-defining events
/// (such as `Engine::Init`) and `None` for all others. It must report exactly one distinct engine
/// ID, and that ID must match the bundle metadata. Events for which it returns `None` are not
/// checked for engine ownership, so worker events from another engine may still be present.
fn decode_bundle<E>(
    bytes: &[u8],
    identity: &BundleIdentity<'_>,
    engine_id_of: impl Fn(&Event<E>) -> Option<Uuid>,
) -> Result<DecodedBundle<E>, BrowserError>
where
    E: DeserializeOwned,
{
    let BundleIdentity {
        model_name,
        schema_digest,
    } = *identity;
    let bundle = quent_browser_bundle::decode(bytes)?;
    if bundle.metadata.model_name != model_name {
        return Err(BrowserError::incompatible_bundle(format!(
            "browser bundle model mismatch: expected {model_name}, got {}",
            bundle.metadata.model_name
        )));
    }
    if bundle.metadata.codec != POSTCARD_CODEC {
        return Err(BrowserError::incompatible_bundle(format!(
            "unsupported {model_name} event codec: {}",
            bundle.metadata.codec
        )));
    }
    if bundle.metadata.schema_digest != schema_digest {
        return Err(BrowserError::incompatible_bundle(format!(
            "browser bundle schema mismatch: expected {schema_digest}, got {}",
            bundle.metadata.schema_digest
        )));
    }

    let (events, remainder): (Vec<Event<E>>, &[u8]) = postcard::take_from_bytes(bundle.payload)
        .map_err(|error| {
            BrowserError::invalid_bundle(format!("unable to decode {model_name} events: {error}"))
        })?;

    if !remainder.is_empty() {
        return Err(BrowserError::invalid_bundle(format!(
            "unexpected data after {model_name} events: {}",
            remainder.len()
        )));
    }

    let engine_ids = events
        .iter()
        .filter_map(engine_id_of)
        .collect::<HashSet<_>>();
    if engine_ids.len() != 1 {
        return Err(BrowserError::invalid_bundle(format!(
            "expected exactly one {model_name} engine, found {}",
            engine_ids.len()
        )));
    }
    let engine_id = *engine_ids.iter().next().expect("one engine was validated");
    if engine_id != bundle.metadata.engine_id {
        return Err(BrowserError::invalid_bundle(
            "browser bundle engine ID does not match its events",
        ));
    }
    Ok(DecodedBundle {
        engine_id,
        context_ids: bundle.metadata.context_ids,
        events,
    })
}

/// Load a [`BrowserService`] by decoding and validating `bytes`.
///
/// This is the loader that [`export_wasm_browser_server!`](crate::export_wasm_browser_server)
/// expects. `identity` specifies the model name and schema digest expected by this analyzer
/// build. The `engine_id_of` callback returns the engine ID for
/// identity-defining events and `None` for all others. It must report exactly
/// one distinct ID, matching the bundle metadata. Events for which it returns
/// `None` are not checked for engine ownership.
pub fn load_browser_service<A>(
    bytes: &[u8],
    identity: &BundleIdentity<'_>,
    engine_id_of: impl Fn(&Event<A::Event>) -> Option<Uuid>,
) -> Result<BrowserService<A>, BrowserError>
where
    A: UiAnalyzer,
    A::Event: DeserializeOwned,
{
    let DecodedBundle {
        engine_id,
        context_ids,
        events,
    } = decode_bundle(bytes, identity, engine_id_of)?;
    let analyzer = A::try_new(engine_id, events.into_iter()).map_err(BrowserError::from)?;
    Ok(BrowserService::new(analyzer, engine_id, context_ids))
}

#[cfg(test)]
mod tests {
    use quent_browser_bundle::{Capabilities, FORMAT_VERSION, Metadata};
    use serde::{Deserialize, Serialize};

    use super::*;

    #[derive(Debug, Serialize, Deserialize)]
    enum ToyEvent {
        Engine,
        Other,
    }

    const IDENTITY: BundleIdentity<'static> = BundleIdentity {
        model_name: "toy",
        schema_digest: "sha256:toy",
    };

    fn engine_id_of(event: &Event<ToyEvent>) -> Option<Uuid> {
        matches!(event.data, ToyEvent::Engine).then_some(event.id)
    }

    fn decode(bytes: &[u8]) -> Result<DecodedBundle<ToyEvent>, BrowserError> {
        decode_bundle(bytes, &IDENTITY, engine_id_of)
    }

    fn metadata(model_name: &str, schema_digest: &str, engine_id: Uuid) -> Metadata {
        Metadata {
            format_version: FORMAT_VERSION,
            model_name: model_name.into(),
            schema_digest: schema_digest.into(),
            model_provenance: None,
            analyzer_revision: "test".into(),
            quent_revision: "test".into(),
            codec: "postcard".into(),
            engine_id,
            context_ids: vec![],
            capabilities: Capabilities::default(),
        }
    }

    /// A bundle whose payload is not an event list, so any decoding error means the identity
    /// checks passed.
    fn undecodable_bundle(model_name: &str, schema_digest: &str) -> Vec<u8> {
        quent_browser_bundle::encode(
            &metadata(model_name, schema_digest, Uuid::nil()),
            b"\xff\xff\xff",
        )
        .unwrap()
    }

    fn bundle_with_metadata(metadata: &Metadata, events: &[Event<ToyEvent>]) -> Vec<u8> {
        quent_browser_bundle::encode(metadata, &postcard::to_allocvec(events).unwrap()).unwrap()
    }

    fn bundle_of(events: &[Event<ToyEvent>], engine_id: Uuid) -> Vec<u8> {
        bundle_with_metadata(
            &metadata(IDENTITY.model_name, IDENTITY.schema_digest, engine_id),
            events,
        )
    }

    fn engine(id: Uuid) -> Event<ToyEvent> {
        Event::new(id, 1, ToyEvent::Engine)
    }

    #[test]
    fn rejects_schema_digest_mismatch_before_decoding_events() {
        let error = decode(&undecodable_bundle(IDENTITY.model_name, "sha256:other")).unwrap_err();
        assert_eq!(error.code(), "incompatible-bundle");
        assert!(error.to_string().contains("schema mismatch"), "{error}");
    }

    #[test]
    fn rejects_model_mismatch_before_decoding_events() {
        let error = decode(&undecodable_bundle("other-model", IDENTITY.schema_digest)).unwrap_err();
        assert_eq!(error.code(), "incompatible-bundle");
        assert!(error.to_string().contains("model mismatch"), "{error}");
    }

    #[test]
    fn rejects_unsupported_codec() {
        let mut metadata = metadata(IDENTITY.model_name, IDENTITY.schema_digest, Uuid::nil());
        metadata.codec = "msgpack".into();
        let error = decode(&quent_browser_bundle::encode(&metadata, b"").unwrap()).unwrap_err();
        assert_eq!(error.code(), "incompatible-bundle");
        assert!(error.to_string().contains("codec"), "{error}");
    }

    #[test]
    fn proceeds_to_decoding_when_identity_matches() {
        let error = decode(&undecodable_bundle(
            IDENTITY.model_name,
            IDENTITY.schema_digest,
        ))
        .unwrap_err();
        assert_eq!(error.code(), "invalid-bundle");
        assert!(
            error.to_string().contains("unable to decode toy events"),
            "{error}"
        );
    }

    #[test]
    fn rejects_trailing_payload_data() {
        let id = Uuid::now_v7();
        let events = [engine(id)];
        let mut payload = postcard::to_allocvec(events.as_slice()).unwrap();
        payload.extend_from_slice(&[1, 2, 3]);
        let bytes = quent_browser_bundle::encode(
            &metadata(IDENTITY.model_name, IDENTITY.schema_digest, id),
            &payload,
        )
        .unwrap();

        let error = decode(&bytes).unwrap_err();
        assert_eq!(error.code(), "invalid-bundle");
        assert!(
            error
                .to_string()
                .contains("unexpected data after toy events: 3"),
            "{error}"
        );
    }

    #[test]
    fn classifies_container_errors() {
        let error = decode(&[0, 1, 2]).unwrap_err();
        assert_eq!(error.code(), "invalid-bundle");
        assert!(error.to_string().contains("truncated"), "{error}");
    }

    #[test]
    fn rejects_bundle_without_exactly_one_engine() {
        let id = Uuid::now_v7();
        let none = decode(&bundle_of(&[], id)).unwrap_err();
        assert_eq!(none.code(), "invalid-bundle");
        assert!(none.to_string().contains("found 0"), "{none}");

        let two = decode(&bundle_of(&[engine(id), engine(Uuid::now_v7())], id)).unwrap_err();
        assert_eq!(two.code(), "invalid-bundle");
        assert!(two.to_string().contains("found 2"), "{two}");

        // Events that are not engine events are not counted.
        let other = Event::new(Uuid::now_v7(), 2, ToyEvent::Other);
        decode(&bundle_of(&[engine(id), other], id)).expect("one engine plus another event");
    }

    #[test]
    fn rejects_engine_id_that_differs_from_metadata() {
        let error = decode(&bundle_of(&[engine(Uuid::now_v7())], Uuid::nil())).unwrap_err();
        assert_eq!(error.code(), "invalid-bundle");
        assert!(error.to_string().contains("engine ID"), "{error}");
    }

    #[test]
    fn returns_events_and_contexts() {
        let id = Uuid::now_v7();
        let context = Uuid::now_v7();
        let mut metadata = metadata(IDENTITY.model_name, IDENTITY.schema_digest, id);
        metadata.context_ids = vec![context];
        let bytes = bundle_with_metadata(&metadata, &[engine(id)]);

        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded.engine_id, id);
        assert_eq!(decoded.context_ids, vec![context]);
        assert_eq!(decoded.events.len(), 1);
    }
}
