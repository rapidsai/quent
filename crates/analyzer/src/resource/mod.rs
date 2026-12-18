// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Resource integration for stored entities.

#[doc(hidden)]
pub mod native;

pub use quent_resource::analysis::{
    BoundUpdate, CapacityBound, CapacityDecl, CapacityKind, CapacityValue, ResourceClaim,
    ResourceClaims, ResourceHandle, ResourceMarker,
};
