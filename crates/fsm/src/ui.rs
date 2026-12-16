// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Type-erased views of finite-state machine instances for the UI.

use quent_dynamic_attributes::DynamicAttribute;
use quent_time::TimeSec;
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

/// The capacities an FSM state uses on one resource.
#[derive(TS, Serialize, Clone, Debug)]
pub struct FsmResourceUsage {
    /// The resource ID being used.
    pub resource: Uuid,
    /// The capacities being used (name, optional value).
    pub capacities: Vec<(String, Option<u64>)>,
}

/// A transition in an FSM.
#[derive(TS, Serialize, Clone, Debug)]
pub struct FsmTransition {
    /// The name of the state this transition enters.
    pub name: String,
    // TODO(johanpel): Consider generic transition metadata so the resource crate
    // can define how resource usages are attached.
    /// The resource usages of this state.
    pub usages: Vec<FsmResourceUsage>,
    /// The timestamp in seconds relative to an epoch.
    pub timestamp: TimeSec,
    /// Attributes recorded by the application's instrumentation.
    pub attributes: Vec<DynamicAttribute>,
    /// Attributes computed by the application's analyzer (e.g. a per-span
    /// rate), rendered separately from the recorded ones.
    pub derived_attributes: Vec<DynamicAttribute>,
}

/// A run-time defined Finite-State-Machine.
#[derive(TS, Serialize, Clone, Debug)]
pub struct FiniteStateMachine {
    /// The ID of this FSM.
    pub id: Uuid,
    /// The type name of this FSM.
    pub type_name: String,
    /// The instance name of this FSM.
    pub instance_name: String,
    /// The transitions of this FSM.
    pub transitions: Vec<FsmTransition>,
}
