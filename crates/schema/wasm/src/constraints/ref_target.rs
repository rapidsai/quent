// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_constraints::Constraint;
use quent_ref_target::{RefTarget, RefTargetConstraint};
use quent_schema::DataType;
use wasm_bindgen::prelude::*;

use crate::{DataTypeView, SchemaPath};

#[wasm_bindgen]
impl DataTypeView {
    /// The declared target entity path, if a target constraint is present.
    /// Returns an error if the target path is invalid.
    #[wasm_bindgen(getter, js_name = referenceTarget)]
    pub fn reference_target(&self) -> Result<Option<SchemaPath>, JsError> {
        let DataType::EntityRef { annotations, .. } = self.inner() else {
            return Ok(None);
        };
        if !annotations.has_constraint(RefTargetConstraint::NAME) {
            return Ok(None);
        }
        RefTarget::from_annotations(annotations)
            .map(|target| Some(SchemaPath(target.into())))
            .ok_or_else(|| {
                JsError::new(&format!(
                    "{}: invalid {} target path",
                    self.field.location(),
                    RefTargetConstraint::NAME
                ))
            })
    }
}
