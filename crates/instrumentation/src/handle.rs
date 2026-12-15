// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Backing handle types used by generated instrumentation libraries.

use std::sync::Arc;

use crate::{Event, InstrumentedEntity, ObserverInner};
use quent_time::TimeUnixNanoSec;

/// An error from emitting through a generated entity handle.
#[derive(Debug, thiserror::Error)]
pub enum HandleError {
    /// A once-cardinality event was emitted more than once for one entity
    /// instance.
    #[error("once-event `{event}` already emitted for this entity instance")]
    OnceAlreadyEmitted {
        /// Name of the event that was re-emitted.
        event: &'static str,
    },
}

/// Common operations for generated handles.
///
/// Generated local newtypes wrap this type so they can add inherent
/// entity-specific event methods.
///
/// Hidden because generated handle newtypes are the application-facing API.
#[doc(hidden)]
pub struct HandleInner<E: InstrumentedEntity> {
    id: crate::Uuid,
    /// One bit per once-cardinality event, set once that event is emitted.
    once_flags: u64,
    observer: Arc<ObserverInner<E::Payload>>,
}

impl<E: InstrumentedEntity> HandleInner<E> {
    pub(crate) fn new(observer: Arc<ObserverInner<E::Payload>>) -> Self {
        Self::with_id(crate::Uuid::now_v7(), observer)
    }

    pub(crate) fn with_id(id: crate::Uuid, observer: Arc<ObserverInner<E::Payload>>) -> Self {
        Self {
            id,
            once_flags: 0,
            observer,
        }
    }

    /// Returns the entity instance ID.
    pub fn id(&self) -> crate::Uuid {
        self.id
    }

    /// Returns a typed reference to this instance carrying no data.
    pub fn as_entity_ref(&self) -> crate::EntityRef<E> {
        crate::EntityRef::new(self.id(), ())
    }

    /// Returns a typed reference to this instance carrying `data`.
    pub fn as_entity_ref_with<T>(&self, data: T) -> crate::EntityRef<E, T> {
        crate::EntityRef::new(self.id(), data)
    }

    /// Returns an untyped reference to this instance carrying no data.
    pub fn as_any_entity_ref(&self) -> crate::EntityRef<crate::AnyEntity> {
        crate::EntityRef::new(self.id(), ())
    }

    /// Returns an untyped reference to this instance carrying `data`.
    pub fn as_any_entity_ref_with<T>(&self, data: T) -> crate::EntityRef<crate::AnyEntity, T> {
        crate::EntityRef::new(self.id(), data)
    }

    /// Emits an event without cardinality tracking.
    ///
    /// Hidden because generated event methods provide the typed API.
    #[doc(hidden)]
    pub fn emit(&self, event: E::Payload) {
        self.observer
            .send_with(event, |event| Event::new_now(self.id, event));
    }

    /// Emits an event at a caller-supplied Unix-nanosecond timestamp without
    /// cardinality tracking.
    ///
    /// Hidden because generated event methods provide the typed API.
    #[doc(hidden)]
    pub fn emit_at(&self, timestamp: TimeUnixNanoSec, event: E::Payload) {
        self.observer
            .send_with(event, |event| Event::new(self.id, timestamp, event));
    }

    pub(crate) fn emit_with_timestamp(
        &self,
        timestamp: Option<TimeUnixNanoSec>,
        event: E::Payload,
    ) {
        match timestamp {
            Some(timestamp) => self.emit_at(timestamp, event),
            None => self.emit(event),
        }
    }

    /// Emits an event unless the bit at `INDEX` was previously set.
    ///
    /// Hidden because generated once-event methods provide the typed API.
    ///
    /// # Errors
    ///
    /// Returns [`HandleError`](crate::HandleError) when the event was already emitted.
    #[doc(hidden)]
    pub fn emit_once<const INDEX: u32>(
        &mut self,
        event_name: &'static str,
        event: E::Payload,
    ) -> Result<(), HandleError> {
        self.emit_once_with_timestamp::<INDEX>(event_name, None, event)
    }

    /// Emits an event at a caller-supplied Unix-nanosecond timestamp unless
    /// the bit at `INDEX` was previously set.
    ///
    /// Hidden because generated once-event methods provide the typed API.
    ///
    /// # Errors
    ///
    /// Returns [`HandleError`](crate::HandleError) when the event was already emitted.
    #[doc(hidden)]
    pub fn emit_once_at<const INDEX: u32>(
        &mut self,
        event_name: &'static str,
        timestamp: TimeUnixNanoSec,
        event: E::Payload,
    ) -> Result<(), HandleError> {
        self.emit_once_with_timestamp::<INDEX>(event_name, Some(timestamp), event)
    }

    fn emit_once_with_timestamp<const INDEX: u32>(
        &mut self,
        event_name: &'static str,
        timestamp: Option<TimeUnixNanoSec>,
        event: E::Payload,
    ) -> Result<(), HandleError> {
        const { assert!(INDEX < u64::BITS, "once-event bit index out of range") };
        let mask = 1u64 << INDEX;
        if self.once_flags & mask != 0 {
            return Err(HandleError::OnceAlreadyEmitted { event: event_name });
        }
        self.once_flags |= mask;
        self.emit_with_timestamp(timestamp, event);
        Ok(())
    }

    /// Returns whether the bit at `INDEX` has been set.
    ///
    /// Hidden because generated once-event methods expose named checks.
    #[doc(hidden)]
    pub fn is_emitted<const INDEX: u32>(&self) -> bool {
        const { assert!(INDEX < u64::BITS, "once-event bit index out of range") };
        self.once_flags & (1u64 << INDEX) != 0
    }
}
