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
    #[wasm_bindgen(getter, js_name = referenceTarget)]
    pub fn reference_target(&self) -> Option<SchemaPath> {
        let DataType::EntityRef { annotations, .. } = self.inner() else {
            return None;
        };
        if !annotations.has_constraint(RefTargetConstraint::NAME) {
            return None;
        }
        let target = RefTarget::from_annotations(annotations)
            .expect("reference target was validated when opening the schema");
        Some(SchemaPath(target.into()))
    }
}
