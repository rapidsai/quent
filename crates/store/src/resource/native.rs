// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Rust-native resource handle and claim implementation support.

use quent_events::EntityMarker;

use crate::{
    Id, Timestamped,
    entity::native::{NativeEntity, NativeEntityMarker},
    resource::{BoundUpdate, CapacityDecl, CapacityValue, ResourceClaim, ResourceHandle},
};

/// Associates a resource marker with its capacity declarations and recorded bounds.
#[doc(hidden)]
pub trait NativeResourceMarker: NativeEntityMarker {
    /// The capacity declarations shared by this resource type.
    const CAPACITIES: &'static [CapacityDecl];

    /// Reads bound updates in event order from a timestamp-ordered sequence.
    fn bound_updates(
        _events: &[Timestamped<Self::Payload>],
    ) -> impl Iterator<Item = BoundUpdate> + '_ {
        std::iter::empty()
    }
}

impl<E: NativeResourceMarker> ResourceHandle for NativeEntity<E> {
    fn capacities(&self) -> &'static [CapacityDecl] {
        E::CAPACITIES
    }

    fn bound_updates(&self) -> impl Iterator<Item = BoundUpdate> + '_ {
        E::bound_updates(self.event_sequence().events())
    }
}

/// A claim represented by its resource ID and inline capacity values.
#[doc(hidden)]
pub struct NativeResourceClaim<R: EntityMarker, const N: usize> {
    id: Id<R>,
    values: [Option<CapacityValue>; N],
}

impl<R: EntityMarker, const N: usize> NativeResourceClaim<R, N> {
    /// Creates a claim whose absent capacity values are omitted during iteration.
    pub fn new(id: Id<R>, values: [Option<CapacityValue>; N]) -> Self {
        Self { id, values }
    }
}

impl<R: EntityMarker, const N: usize> ResourceClaim<R> for NativeResourceClaim<R, N> {
    fn resource_id(&self) -> Id<R> {
        Id::new(self.id.uuid())
    }

    fn values(&self) -> impl Iterator<Item = CapacityValue> + '_ {
        self.values.iter().flatten().copied()
    }
}
