// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Interpretations of schema annotations defined by semantic modules.

mod dag;
mod fsm;
mod log;
mod metric;
mod os;
mod ref_target;
mod ref_tree;
mod resource;

pub use dag::DagRoleKind;
pub use fsm::{FsmStateView, FsmTransition, FsmView};
pub use log::LogDefinition;
pub use metric::MetricDefinition;
pub use os::{OsRole, OsRoleField};
pub use resource::{
    ResourceCapacity, ResourceCapacityKind, ResourceDefinition, ResourceRecord, ResourceRecordKind,
    ResourceUsage,
};
