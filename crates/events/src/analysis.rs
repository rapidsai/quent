// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Access to recorded entity properties.

use std::num::NonZeroUsize;

use quent_time::TimeUnixNanoSec;

use crate::{EntityMarker, EventPayload, Id};

/// Provides identity and event properties for a stored entity.
pub trait EntityHandle {
    /// Entity marker addressed by this handle.
    type Entity: EntityMarker;

    /// Returns the typed entity ID.
    fn id(&self) -> Id<Self::Entity>;

    /// Returns the earliest recorded timestamp.
    fn earliest_timestamp(&self) -> TimeUnixNanoSec;

    /// Returns the latest recorded timestamp.
    fn latest_timestamp(&self) -> TimeUnixNanoSec;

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

    fn num_events(&self) -> NonZeroUsize {
        T::num_events(self)
    }

    fn type_name() -> &'static str {
        T::type_name()
    }
}
