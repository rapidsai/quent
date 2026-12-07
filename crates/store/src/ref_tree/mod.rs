// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Reference Tree integration for stored entities.

mod native;

pub use quent_ref_tree::analysis::{
    Error as RefTreeError, RefTreeChildOf, RefTreeEntityMarker, RefTreeIndex, RefTreeNode,
};
