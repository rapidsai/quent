// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_dag::DagRole;
use quent_schema::Annotations;
use wasm_bindgen::prelude::*;

use crate::{EntityView, FieldView};

/// The role of an entity or reference field in a directed acyclic graph.
#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum DagRoleKind {
    Dag = "dag",
    Vertex = "vertex",
    Edge = "edge",
    MemberOf = "member-of",
    Source = "source",
    Target = "target",
}

#[wasm_bindgen]
impl EntityView {
    /// The entity's role in a directed acyclic graph, if present.
    #[wasm_bindgen(getter, js_name = dagRole)]
    pub fn dag_role(&self) -> Option<DagRoleKind> {
        dag_role(self.inner().annotations())
    }
}

#[wasm_bindgen]
impl FieldView {
    /// The field's role in a directed acyclic graph, if present.
    #[wasm_bindgen(getter, js_name = dagRole)]
    pub fn dag_role(&self) -> Option<DagRoleKind> {
        dag_role(self.inner().annotations())
    }
}

fn dag_role(annotations: &Annotations) -> Option<DagRoleKind> {
    DagRole::from_annotations(annotations)
        .expect("DAG role was validated when opening the schema")
        .map(|role| match role {
            DagRole::Dag => DagRoleKind::Dag,
            DagRole::Vertex => DagRoleKind::Vertex,
            DagRole::Edge => DagRoleKind::Edge,
            DagRole::MemberOf => DagRoleKind::MemberOf,
            DagRole::Source => DagRoleKind::Source,
            DagRole::Target => DagRoleKind::Target,
        })
}
