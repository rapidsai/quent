// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Typed access to stored resources and their claims.

use quent_events::{EntityMarker, Id};

use crate::{EntityHandle, TimeUnixNanoSec, fsm::TransitionHandle};

pub mod native;

/// Provides capacity declarations for a resource type.
pub trait ResourceMarker: EntityMarker {
    /// The capacity declarations shared by all instances of this resource type.
    ///
    /// A unit resource declares one implicit occupancy capacity with a fixed bound of one.
    const CAPACITIES: &'static [CapacityDecl];
}

/// Provides capacity metadata and recorded bounds for a resource entity.
pub trait ResourceHandle: EntityHandle<Entity: ResourceMarker> {
    /// Returns the capacity declarations shared by this resource type.
    fn capacities(&self) -> &'static [CapacityDecl] {
        <Self::Entity as ResourceMarker>::CAPACITIES
    }

    /// Returns recorded bound values in timestamp order.
    ///
    /// An event updates only the capacities for which it carries a bound value.
    /// Each capacity keeps its previous bound when an event omits its value.
    fn bound_updates(&self) -> impl Iterator<Item = BoundUpdate> + '_;
}

impl<T: ResourceHandle + ?Sized> ResourceHandle for &T {
    fn capacities(&self) -> &'static [CapacityDecl] {
        T::capacities(self)
    }

    fn bound_updates(&self) -> impl Iterator<Item = BoundUpdate> + '_ {
        T::bound_updates(self)
    }
}

/// Declares a capacity provided by a resource type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapacityDecl {
    /// The name used to match claim values and bound updates to this capacity.
    pub name: &'static str,
    /// How to interpret a claim value over its usage span.
    pub kind: CapacityKind,
    /// How to determine the upper bound, if any.
    pub bound: CapacityBound,
}

/// Defines how a claimed quantity is interpreted over the span of resource usage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityKind {
    /// The quantity held throughout the usage span.
    Occupancy,
    /// The total quantity processed over the usage span.
    Rate,
}

/// Defines where to obtain a capacity's upper bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityBound {
    /// The resource type declares no upper bound for this capacity.
    Unbounded,
    /// The bound applies throughout the recording, such as one for a unit resource.
    Fixed(u64),
    /// Events on the resource entity carry bound values.
    Recorded,
}

/// A bound value recorded by a resource event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundUpdate {
    /// The timestamp of the event that supplied the bound.
    pub timestamp: TimeUnixNanoSec,
    /// The matching [`CapacityDecl::name`] on the resource type.
    pub capacity: &'static str,
    /// The upper bound assigned to the named capacity by this event.
    pub value: u64,
}

/// Provides the claims on resource type `R` made by entering an FSM state.
pub trait ResourceClaims<R: EntityMarker>: TransitionHandle {
    /// A claim that may borrow from the transition.
    type Claim<'a>: ResourceClaim<R>
    where
        Self: 'a;

    /// Returns the claims carried by this transition.
    ///
    /// Each claim applies until the next transition of the same FSM.
    /// Multiple recorded claims on the same resource are yielded separately.
    fn claims(&self) -> impl Iterator<Item = Self::Claim<'_>>;
}

/// A recorded claim on one resource instance.
pub trait ResourceClaim<R: EntityMarker> {
    /// Returns the referenced resource ID, which may be absent from the store.
    fn resource_id(&self) -> Id<R>;

    /// Returns the capacity values present in the claim, including explicit zeros.
    ///
    /// A claim on a unit resource yields a value of one for its implicit capacity.
    /// Match values to capacity declarations by name. Iteration order is unspecified.
    fn values(&self) -> impl Iterator<Item = CapacityValue> + '_;
}

/// A quantity claimed from a named capacity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapacityValue {
    /// The matching [`CapacityDecl::name`] on the claimed resource type.
    pub capacity: &'static str,
    /// The claimed quantity, interpreted according to [`CapacityDecl::kind`].
    pub value: u64,
}
