// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Task FSM analysis types.

use quent_analyzer::{
    EntityHandle,
    entity::{Id, native::NativeEntity},
    events::EntityMarker,
    fsm::{FsmHandle, FsmStateHandle},
    resource::{CapacityValue, ResourceClaim, ResourceClaims},
};
use quent_events::EventPayload;
use quent_time::{TimeUnixNanoSec, Timestamp, span::SpanUnixNanoSec};
use smallvec::SmallVec;
use uuid::Uuid;

use crate::schema::{self, task::TaskTransitionHandle};

/// A stored Task FSM with resource claims for its states.
#[derive(Clone, Copy, Debug)]
pub struct Task<'a>(&'a NativeEntity<schema::Task>);

impl<'a> Task<'a> {
    pub(crate) const TYPE_NAME: &'static str = schema::TaskEvent::NAME;

    pub(crate) fn new(events: &'a NativeEntity<schema::Task>) -> Self {
        Self(events)
    }

    pub fn operator_id(&self) -> Option<Id<schema::Operator>> {
        self.0.parent_id()
    }

    pub fn active_span(&self) -> Option<SpanUnixNanoSec> {
        let start = self.0.transition(1)?.timestamp();
        let end = self.0.latest_timestamp();
        SpanUnixNanoSec::try_new(start, end).ok()
    }

    pub fn transitions(&self) -> impl ExactSizeIterator<Item = TaskTransitionHandle<'_>> {
        self.0.transitions()
    }

    pub(crate) fn states(
        &self,
    ) -> impl Iterator<Item = FsmStateHandle<TaskTransitionHandle<'a>>> + use<'a> {
        self.0.states()
    }

    pub(crate) fn usages(
        &self,
    ) -> impl Iterator<Item = (&'static str, SpanUnixNanoSec, Claim)> + use<'a> {
        self.states().flat_map(|state| {
            let name = state.name();
            let span = state.span();
            claims(state.opening_transition())
                .into_iter()
                .map(move |claim| (name, span, claim))
        })
    }
}

impl EntityHandle for Task<'_> {
    type Entity = schema::Task;

    fn id(&self) -> Id<Self::Entity> {
        self.0.id()
    }

    fn earliest_timestamp(&self) -> TimeUnixNanoSec {
        self.0.earliest_timestamp()
    }

    fn latest_timestamp(&self) -> TimeUnixNanoSec {
        self.0.latest_timestamp()
    }

    fn num_events(&self) -> std::num::NonZeroUsize {
        self.0.num_events()
    }
}

impl std::ops::Deref for Task<'_> {
    type Target = NativeEntity<schema::Task>;

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

pub(crate) struct Claim {
    pub(crate) resource_id: Uuid,
    pub(crate) capacities: SmallVec<[CapacityValue; 1]>,
}

pub(crate) fn claims(transition: &TaskTransitionHandle<'_>) -> SmallVec<[Claim; 3]> {
    fn claims<'a, R>(transition: &'a impl ResourceClaims<R>) -> impl Iterator<Item = Claim> + 'a
    where
        R: EntityMarker + 'a,
    {
        transition.claims().map(|claim| Claim {
            resource_id: claim.resource_id().uuid(),
            capacities: claim.values().collect(),
        })
    }

    let mut usages = SmallVec::new();
    usages.extend(claims::<schema::TaskExecutorThread>(transition));
    usages.extend(claims::<schema::StorageChannel>(transition));
    usages.extend(claims::<schema::PcieChannel>(transition));
    usages.extend(claims::<schema::HostMemory>(transition));
    usages.extend(claims::<schema::GpuMemory>(transition));
    usages.extend(claims::<schema::NetworkChannel>(transition));
    usages
}
