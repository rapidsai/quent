// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Example implementations of the resource access that Store Build will generate.

use std::num::NonZeroUsize;

use quent_store::{
    EntityHandle, Id, TimeUnixNanoSec,
    entity::native::{NativeEntity, NativeEntityMarker},
    events::EntityRef,
    resource::{
        BoundUpdate, CapacityBound, CapacityDecl, CapacityKind, CapacityValue, ResourceClaim,
        ResourceClaims, ResourceHandle,
    },
};

use crate::demo::{
    MemoryPool, MemoryPoolUsage, Thread, ThreadUsage, memory_pool::MemoryPoolEvents,
    query::QueryTransitionHandle,
};

const UNIT_CAPACITY: CapacityDecl = CapacityDecl {
    name: "unit",
    kind: CapacityKind::Occupancy,
    bound: CapacityBound::Fixed(1),
};

const MEMORY_CAPACITY: CapacityDecl = CapacityDecl {
    name: "bytes",
    kind: CapacityKind::Occupancy,
    bound: CapacityBound::Recorded,
};

pub(super) struct DemoResource<'a, E: NativeEntityMarker>(pub(super) &'a NativeEntity<E>);

impl<E: NativeEntityMarker> EntityHandle for DemoResource<'_, E> {
    type Entity = E;

    fn id(&self) -> Id<E> {
        self.0.id()
    }

    fn earliest_timestamp(&self) -> TimeUnixNanoSec {
        self.0.earliest_timestamp()
    }

    fn latest_timestamp(&self) -> TimeUnixNanoSec {
        self.0.latest_timestamp()
    }

    fn num_events(&self) -> NonZeroUsize {
        self.0.num_events()
    }
}

impl ResourceHandle for DemoResource<'_, Thread> {
    fn capacities(&self) -> &'static [CapacityDecl] {
        &[UNIT_CAPACITY]
    }

    fn bound_updates(&self) -> impl Iterator<Item = BoundUpdate> + '_ {
        std::iter::empty()
    }
}

impl ResourceHandle for DemoResource<'_, MemoryPool> {
    fn capacities(&self) -> &'static [CapacityDecl] {
        &[MEMORY_CAPACITY]
    }

    fn bound_updates(&self) -> impl Iterator<Item = BoundUpdate> + '_ {
        let event = self.0.created();
        std::iter::once(BoundUpdate {
            timestamp: event.timestamp(),
            capacity: MEMORY_CAPACITY.name,
            value: event.limits().bytes,
        })
    }
}

impl ResourceClaim<Thread> for &EntityRef<Thread, ThreadUsage> {
    fn resource_id(&self) -> Id<Thread> {
        Id::from(*self)
    }

    fn values(&self) -> impl Iterator<Item = CapacityValue> + '_ {
        std::iter::once(CapacityValue {
            capacity: UNIT_CAPACITY.name,
            value: 1,
        })
    }
}

impl ResourceClaims<Thread> for QueryTransitionHandle<'_> {
    type Claim<'a>
        = &'a EntityRef<Thread, ThreadUsage>
    where
        Self: 'a;

    fn claims(&self) -> impl Iterator<Item = Self::Claim<'_>> {
        match self {
            Self::Running(running) => Some(running.thread()),
            Self::Submitted(_) | Self::Ready(_) => None,
        }
        .into_iter()
    }
}

impl ResourceClaim<MemoryPool> for &EntityRef<MemoryPool, MemoryPoolUsage> {
    fn resource_id(&self) -> Id<MemoryPool> {
        Id::from(*self)
    }

    fn values(&self) -> impl Iterator<Item = CapacityValue> + '_ {
        std::iter::once(CapacityValue {
            capacity: MEMORY_CAPACITY.name,
            value: self.data.bytes,
        })
    }
}

impl ResourceClaims<MemoryPool> for QueryTransitionHandle<'_> {
    type Claim<'a>
        = &'a EntityRef<MemoryPool, MemoryPoolUsage>
    where
        Self: 'a;

    fn claims(&self) -> impl Iterator<Item = Self::Claim<'_>> {
        match self {
            Self::Running(running) => Some(running.memory()),
            Self::Submitted(_) | Self::Ready(_) => None,
        }
        .into_iter()
    }
}
