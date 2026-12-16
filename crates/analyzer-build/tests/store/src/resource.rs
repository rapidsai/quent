// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_analyzer::{
    EntityStore,
    entity::native::NativeStore,
    fsm::FsmHandle,
    resource::{
        CapacityBound, CapacityKind, ResourceClaim, ResourceClaims, ResourceHandle, ResourceMarker,
    },
};

#[allow(unused_imports, dead_code)]
mod model {
    include!(concat!(env!("OUT_DIR"), "/resourcedemo.rs"));
}

use model::{
    EntityRef, Event, Limits, Usage, Uuid, Worker, WorkerEvent,
    hardware::{Memory, MemoryEvent, memory::MemoryEvents},
};

#[test]
fn reads_present_claims_from_a_list_of_references() {
    let worker_id = Uuid::from_u128(1);
    let first = Uuid::from_u128(2);
    let second = Uuid::from_u128(3);
    let store = NativeStore::<Worker>::try_from_events([
        Event::new(
            worker_id,
            10,
            WorkerEvent::Claim {
                seq: 0,
                claims: vec![
                    EntityRef::new(
                        first,
                        Some(Usage {
                            bytes: Some(0),
                            ops: 25,
                        }),
                    ),
                    EntityRef::new(first, None),
                    EntityRef::new(
                        second,
                        Some(Usage {
                            bytes: None,
                            ops: 50,
                        }),
                    ),
                ],
            },
        ),
        Event::new(worker_id, 10, WorkerEvent::Done { seq: 1 }),
    ])
    .unwrap();
    let worker = store.entity(worker_id).unwrap().unwrap();
    let state = worker.first().unwrap();
    assert_eq!(state.span().start(), state.span().end());
    let claims = ResourceClaims::<Memory>::claims(state.opening_transition())
        .map(|claim| {
            (
                claim.resource_id().uuid(),
                claim
                    .values()
                    .map(|value| (value.capacity, value.value))
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        claims,
        [
            (first, vec![("bytes", 0), ("ops", 25)]),
            (second, vec![("ops", 50)])
        ]
    );
    assert_eq!(
        ResourceClaims::<Memory>::claims(state.closing_transition()).count(),
        0
    );
}

#[test]
fn reads_declared_capacities_and_bounds_in_event_order() {
    let id = Uuid::from_u128(1);
    let store = NativeStore::<Memory>::try_from_events([
        Event::new(
            id,
            20,
            MemoryEvent::BoundUpdates {
                limit: Some(Limits { bytes: 200 }),
            },
        ),
        Event::new(
            id,
            10,
            MemoryEvent::Capacities {
                limit: Limits { bytes: 100 },
            },
        ),
        Event::new(id, 15, MemoryEvent::BoundUpdates { limit: None }),
    ])
    .unwrap();
    let memory = store.entity(id).unwrap().unwrap();
    assert_eq!(memory.capacities(), Memory::CAPACITIES);
    assert_eq!(memory.event_capacities().unwrap().limit().bytes, 100);
    assert_eq!(memory.event_bound_updates().count(), 2);
    let capacities = Memory::CAPACITIES
        .iter()
        .map(|capacity| (capacity.name, capacity.kind, capacity.bound))
        .collect::<Vec<_>>();
    assert_eq!(
        capacities,
        [
            ("bytes", CapacityKind::Occupancy, CapacityBound::Recorded),
            ("ops", CapacityKind::Rate, CapacityBound::Unbounded),
        ]
    );
    let updates = memory
        .bound_updates()
        .map(|update| (update.timestamp, update.capacity, update.value))
        .collect::<Vec<_>>();
    assert_eq!(updates, [(10, "bytes", 100), (20, "bytes", 200)]);
}
