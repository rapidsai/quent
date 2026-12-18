// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Typed access to stored entities.

use quent_events::EntityMarker;

use crate::entity::sequence::EventSequence;

pub mod native;
pub mod sequence;

pub use quent_events::{Id, analysis::EntityHandle};

/// Lists typed entity IDs and provides borrowed entity handles.
pub trait EntityStore<E: EntityMarker> {
    /// Error returned when entity access fails.
    type Error;
    /// Handle type returned by this store.
    type Handle<'a>: EntityHandle<Entity = E>
    where
        Self: 'a;

    /// Iterates over typed entity IDs.
    fn entity_ids(&self) -> Result<impl Iterator<Item = Id<E>>, Self::Error>;

    /// Iterates over borrowed handles in unspecified order.
    fn entities(&self) -> Result<impl Iterator<Item = Self::Handle<'_>>, Self::Error>;

    /// Returns a borrowed handle, or `None` when the entity is absent.
    fn entity(&self, entity_id: impl Into<Id<E>>) -> Result<Option<Self::Handle<'_>>, Self::Error>;
}

/// Provides borrowed, timestamp-ordered raw event sequences for an entity marker.
pub trait BorrowedEventSequenceStore<E: EntityMarker>: EntityStore<E> {
    /// Borrows the selected sequence.
    ///
    /// # Errors
    ///
    /// Returns an error if the entity ID is absent from this store.
    fn event_sequence(&self, entity_id: Id<E>) -> Result<&EventSequence<E>, Self::Error>;
}

/// Provides owned, timestamp-ordered raw event sequences for an entity marker.
pub trait OwnedEventSequenceStore<E: EntityMarker>: EntityStore<E> {
    /// Returns an owned sequence without changing the store.
    ///
    /// # Errors
    ///
    /// Returns an error if the entity ID is absent from this store.
    fn event_sequence_owned(&self, entity_id: Id<E>) -> Result<EventSequence<E>, Self::Error>;
}
