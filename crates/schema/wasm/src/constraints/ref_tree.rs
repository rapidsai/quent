// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_constraints::Constraint;
use quent_ref_tree::RefTreeConstraint;
use quent_schema::DataType;
use wasm_bindgen::prelude::*;

use crate::DataTypeView;

#[wasm_bindgen]
impl DataTypeView {
    #[wasm_bindgen(getter, js_name = isTreeReference)]
    pub fn is_tree_reference(&self) -> bool {
        matches!(&self.ty, DataType::EntityRef { annotations, .. } if annotations.has_constraint(RefTreeConstraint::NAME))
    }
}
