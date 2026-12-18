// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Instrumented entity markers used by generated instrumentation libraries.

use std::sync::Arc;

use crate::{HandleInner, ObserverInner};

/// Adds instrumentation context and handle types to an entity marker.
pub trait InstrumentedEntity: quent_events::EntityMarker<Payload: Send + 'static> + Sized {
    /// Instrumentation context containing this entity.
    type Context;

    /// Generated handle for this entity.
    type Handle: From<HandleInner<Self>>;
}

/// Provides handles for an entity type through its shared event observer.
pub struct Observer<E: InstrumentedEntity> {
    inner: Arc<ObserverInner<E::Payload>>,
}

impl<E: InstrumentedEntity> Clone for Observer<E> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<E: InstrumentedEntity> Observer<E> {
    /// Creates an observer backed by `inner`.
    ///
    /// Hidden because generated models construct observers; callers obtain them
    /// through their model context.
    #[doc(hidden)]
    pub fn new(inner: Arc<ObserverInner<E::Payload>>) -> Self {
        Self { inner }
    }

    /// Returns the number of events forwarded to the exporter for this entity
    /// type in this context.
    ///
    /// The count updates only after the exporter returns from processing a
    /// whole batch. It includes all events in that batch, even failed attempts.
    ///
    /// The count **does not guarantee** that the exporter has finished
    /// exporting the events. No-op observers always return zero.
    pub fn num_events_forwarded_to_exporter(&self) -> u64 {
        self.inner.num_events_forwarded_to_exporter()
    }

    /// Creates a handle for a fresh entity instance.
    pub fn handle(&self) -> E::Handle {
        HandleInner::new(Arc::clone(&self.inner)).into()
    }

    /// Creates a handle for the entity instance identified by `id`.
    pub fn handle_with_id(&self, id: crate::Uuid) -> E::Handle {
        HandleInner::with_id(id, Arc::clone(&self.inner)).into()
    }

    /// Forwards an existing event through this observer.
    #[doc(hidden)]
    pub fn forward(&self, event: crate::Event<E::Payload>) {
        self.inner.send(event);
    }
}
