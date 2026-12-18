// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Resources and their grouping in UI responses.

use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

/// An FSM filter offered by a resource timeline.
#[derive(TS, Serialize, Clone, Debug, PartialEq, Eq)]
pub enum FsmTypeSelection {
    All,
    Type(String),
}

/// Analyzer presentation metadata for a resource type.
#[derive(TS, Serialize, Clone, Debug, Default)]
pub struct ResourceTypePresentation {
    /// The absolute schema path in `namespace::Entity` form.
    pub schema_path: String,
    /// Quantity specification keys by capacity name.
    pub capacity_quantities: std::collections::HashMap<String, String>,
    /// The available FSM filters in display order, with the first entry
    /// selected initially.
    pub display_order: Vec<FsmTypeSelection>,
}

/// A Resource.
#[derive(TS, Serialize, Clone, Debug, Default)]
pub struct Resource {
    /// The ID of this Resource.
    pub id: Uuid,
    /// The name of this Resource.
    pub instance_name: String,
    /// The unique type name of this Resource.
    pub type_name: String,
    /// The id of the parent resource group.
    pub parent_group_id: Uuid,
}

/// A type of [`ResourceGroup`].
#[derive(TS, Serialize, Clone, Debug, Default)]
pub struct ResourceGroupTypeDecl {
    /// The name of the type of Resource Group
    pub name: String,
    /// The FSM filters in preferred display order.
    ///
    /// The UI initially selects the first entry applicable to the selected
    /// resource type.
    pub display_order: Vec<FsmTypeSelection>,
    /// The resource type names in this group or its descendants, with the
    /// preferred resource type first.
    pub contains_resource_types: Vec<String>,
}

impl ResourceGroupTypeDecl {
    /// Replaces the FSM filter choices and their preferred display order.
    pub fn with_display_order(mut self, display_order: impl Into<Vec<FsmTypeSelection>>) -> Self {
        self.display_order = display_order.into();
        self
    }

    /// Replaces the resource type preferences; the first type present in the
    /// group is selected initially.
    pub fn with_resource_type_order(mut self, resource_types: impl Into<Vec<String>>) -> Self {
        self.contains_resource_types = resource_types.into();
        self
    }
}

/// A Group of [`Resource`]s.
#[derive(TS, Serialize, Clone, Debug, Default)]
pub struct ResourceGroup {
    /// The ID of this Resource Group.
    pub id: Uuid,
    /// The name of the type of Resource Group
    pub type_name: String,
    /// The name of the instance of this Resource Group.
    pub instance_name: String,
    /// The parent of this Resource Group.
    ///
    /// If this is None, it is considered the root of the global application's
    /// resource tree.
    pub parent_group_id: Option<Uuid>,
}

/// A resource group node in a resource tree.
#[derive(TS, Serialize)]
pub struct ResourceGroupNode<T> {
    /// Identifies the entity representing this resource group.
    pub id: T,
    /// Resources and subgroups directly under this group.
    pub children: Vec<ResourceTree<T>>,
}

/// A tree of resources.
#[derive(TS, Serialize)]
pub enum ResourceTree<T> {
    ResourceGroup(ResourceGroupNode<T>),
    Resource(T),
}
