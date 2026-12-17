// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Access to recorded entity properties.

use std::num::NonZeroUsize;

use quent_time::{TimeUnixNanoSec, span::SpanUnixNanoSec};

use crate::{EntityMarker, EventPayload, Id};

/// Provides identity and event properties for a stored entity.
///
/// Every stored entity has at least one recorded event.
pub trait EntityHandle {
    /// Entity marker addressed by this handle.
    type Entity: EntityMarker;

    /// Returns the typed entity ID.
    fn id(&self) -> Id<Self::Entity>;

    /// Returns the earliest recorded timestamp, which must be less than or
    /// equal to [`Self::latest_timestamp`].
    fn earliest_timestamp(&self) -> TimeUnixNanoSec;

    /// Returns the latest recorded timestamp, which must be greater than or
    /// equal to [`Self::earliest_timestamp`].
    fn latest_timestamp(&self) -> TimeUnixNanoSec;

    /// Returns the half-open span from the earliest to the latest recorded event.
    ///
    /// The duration is zero when all events have the same timestamp.
    fn time_span(&self) -> SpanUnixNanoSec {
        SpanUnixNanoSec::try_new(self.earliest_timestamp(), self.latest_timestamp())
            .expect("the earliest timestamp cannot exceed the latest")
    }

    /// Returns the event count.
    fn num_events(&self) -> NonZeroUsize;

    /// Returns the entity type name.
    fn type_name() -> &'static str {
        <<Self::Entity as EntityMarker>::Payload as EventPayload>::NAME
    }
}

impl<T: EntityHandle + ?Sized> EntityHandle for &T {
    type Entity = T::Entity;

    fn id(&self) -> Id<Self::Entity> {
        T::id(self)
    }

    fn earliest_timestamp(&self) -> TimeUnixNanoSec {
        T::earliest_timestamp(self)
    }

    fn latest_timestamp(&self) -> TimeUnixNanoSec {
        T::latest_timestamp(self)
    }

    fn time_span(&self) -> SpanUnixNanoSec {
        T::time_span(self)
    }

    fn num_events(&self) -> NonZeroUsize {
        T::num_events(self)
    }

    fn type_name() -> &'static str {
        T::type_name()
    }
}
