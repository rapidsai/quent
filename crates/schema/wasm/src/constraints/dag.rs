// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_dag::DagRole;
use quent_schema::Annotations;
use wasm_bindgen::prelude::*;

use crate::{EntityView, FieldView};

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
    #[wasm_bindgen(getter, js_name = dagRole)]
    pub fn dag_role(&self) -> Result<Option<DagRoleKind>, JsError> {
        dag_role(self.inner().annotations(), &self.path)
    }
}

#[wasm_bindgen]
impl FieldView {
    #[wasm_bindgen(getter, js_name = dagRole)]
    pub fn dag_role(&self) -> Result<Option<DagRoleKind>, JsError> {
        dag_role(self.field.annotations(), &self.location)
    }
}

fn dag_role(
    annotations: &Annotations,
    location: impl std::fmt::Display,
) -> Result<Option<DagRoleKind>, JsError> {
    Ok(DagRole::from_annotations(annotations)
        .map_err(|error| JsError::new(&format!("{location}: {}: {error}", DagRole::NAME)))?
        .map(|role| match role {
            DagRole::Dag => DagRoleKind::Dag,
            DagRole::Vertex => DagRoleKind::Vertex,
            DagRole::Edge => DagRoleKind::Edge,
            DagRole::MemberOf => DagRoleKind::MemberOf,
            DagRole::Source => DagRoleKind::Source,
            DagRole::Target => DagRoleKind::Target,
        }))
}
