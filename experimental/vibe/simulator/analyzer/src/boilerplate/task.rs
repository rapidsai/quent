// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Task FSM analysis types.

use crate::schema::{self, task::TaskTransitionHandle};
use quent_analyzer::EntityHandle;
use quent_analyzer::{
    entity::{Id, native::NativeEntity},
    events::EntityMarker,
    fsm::{FsmHandle, FsmStateHandle, TransitionHandle},
    resource::{CapacityValue, ResourceClaim, ResourceClaims},
};
use quent_dynamic_attributes::DynamicAttribute;
use quent_events::EventPayload;
use quent_query_engine_analyzer::AnalyzerResult;
use quent_time::{TimeUnixNanoSec, Timestamp, span::SpanUnixNanoSec, to_secs_relative};
use quent_ui::fsm::{FiniteStateMachine, FsmResourceUsage, FsmTransition};
use smallvec::SmallVec;
use uuid::Uuid;

fn transition_attributes(event: TaskTransitionHandle<'_>) -> Vec<DynamicAttribute> {
    match event {
        TaskTransitionHandle::Queueing(event) => vec![DynamicAttribute::string(
            "instance_name",
            event.instance_name().as_str(),
        )],
        TaskTransitionHandle::Computing(event) => vec![
            DynamicAttribute::string("instance_name", event.instance_name().as_str()),
            DynamicAttribute::u64("input_bytes", *event.input_bytes()),
        ],
        _ => Vec::new(),
    }
}

/// A stored Task FSM with resource claims for its states.
#[derive(Clone, Copy, Debug)]
pub struct Task<'a>(&'a NativeEntity<schema::Task>);

impl<'a> Task<'a> {
    pub(crate) const TYPE_NAME: &'static str = schema::TaskEvent::NAME;

    pub(crate) fn new(events: &'a NativeEntity<schema::Task>) -> Self {
        Self(events)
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

impl<'a> Task<'a> {
    pub fn operator_id(&self) -> Option<Id<schema::Operator>> {
        self.0.parent_id()
    }

    pub fn active_span(&self) -> Option<SpanUnixNanoSec> {
        let start = self.0.transition(1)?.timestamp();
        let end = self.0.latest_timestamp();
        SpanUnixNanoSec::try_new(start, end).ok()
    }

    /// Returns a type-erased FSM for the UI, with transition times relative to `epoch`.
    pub fn try_to_ui_fsm(&self, epoch: TimeUnixNanoSec) -> AnalyzerResult<FiniteStateMachine> {
        let mut next_transitions = self.transitions().skip(1);
        let transitions = self
            .transitions()
            .map(|event| {
                let next = next_transitions.next();
                let mut derived_attributes = Vec::new();
                if let TaskTransitionHandle::Computing(computing) = event
                    && let Some(next) = &next
                {
                    let span_secs = (next.timestamp() - event.timestamp()) as f64 / 1e9;
                    if span_secs > 0.0 {
                        derived_attributes.push(DynamicAttribute::f64(
                            "bytes_per_sec",
                            *computing.input_bytes() as f64 / span_secs,
                        ));
                    }
                }
                FsmTransition {
                    name: event.name().to_owned(),
                    usages: next
                        .into_iter()
                        .flat_map(|_| claims(&event))
                        .map(|claim| FsmResourceUsage {
                            resource: claim.resource_id,
                            capacities: claim
                                .capacities
                                .into_iter()
                                .map(|capacity| {
                                    (capacity.capacity.to_owned(), Some(capacity.value))
                                })
                                .collect(),
                        })
                        .collect(),
                    timestamp: to_secs_relative(event.timestamp(), epoch),
                    attributes: transition_attributes(event),
                    derived_attributes,
                }
            })
            .collect();

        let instance_name = match self.0.transition(0) {
            Some(TaskTransitionHandle::Queueing(event)) => event.instance_name().clone(),
            _ => String::new(),
        };
        Ok(FiniteStateMachine {
            id: EntityHandle::id(self).uuid(),
            type_name: Task::TYPE_NAME.to_owned(),
            instance_name,
            transitions,
        })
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
