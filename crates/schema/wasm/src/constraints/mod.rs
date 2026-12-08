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
pub use fsm::{FsmView, StateView, TransitionView};
pub use log::LogView;
pub use metric::MetricView;
pub use os::{OsRole, OsRoleField};
pub use resource::{
    CapacityView, ResourceCapacityKind, ResourceRecordKind, ResourceRecordView, ResourceUsageView,
    ResourceView,
};
