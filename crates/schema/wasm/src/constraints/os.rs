// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_os::OsEntityRole;
use quent_schema::{DataType, Path};
use wasm_bindgen::prelude::*;

use crate::{EntityView, RecordView};

/// The operating system role identified by a process or thread record.
#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum OsRole {
    Process = "process",
    Thread = "thread",
}

/// An event field that identifies an entity as a process or thread.
#[wasm_bindgen(getter_with_clone)]
pub struct OsRoleField {
    /// The event that carries the identifying field.
    #[wasm_bindgen(readonly)]
    pub event: String,
    /// The field within the event that carries a process or thread record.
    #[wasm_bindgen(readonly)]
    pub field: String,
    /// The operating system role identified by the field.
    #[wasm_bindgen(readonly)]
    pub role: OsRole,
}

#[wasm_bindgen]
impl EntityView {
    /// The direct event fields identifying this entity as a process or thread.
    #[wasm_bindgen(getter, js_name = osRoles)]
    pub fn os_roles(&self) -> Vec<OsRoleField> {
        let mut roles = Vec::new();
        for event in self.inner().events() {
            for field in event.fields() {
                if let DataType::Record(path) = field.ty()
                    && let Some(role) = os_role(path)
                {
                    roles.push(OsRoleField {
                        role,
                        event: event.name().to_string(),
                        field: field.name().to_string(),
                    });
                }
            }
        }
        roles
    }
}

#[wasm_bindgen]
impl RecordView {
    /// The role of a recognized process or thread record, if applicable.
    #[wasm_bindgen(getter, js_name = osRole)]
    pub fn os_role(&self) -> Option<OsRole> {
        os_role(self.inner().path())
    }
}

fn os_role(path: &Path) -> Option<OsRole> {
    quent_os::entity_role_for_record(path).map(|role| match role {
        OsEntityRole::Process => OsRole::Process,
        OsEntityRole::Thread => OsRole::Thread,
    })
}
