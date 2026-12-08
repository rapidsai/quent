// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0
use quent_schema::DataType;
use wasm_bindgen::prelude::*;

use crate::{AnnotationsView, SchemaPath};

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum DataTypeKind {
    Bool = "bool",
    Uuid = "uuid",
    String = "string",
    U8 = "u8",
    U16 = "u16",
    U32 = "u32",
    U64 = "u64",
    I8 = "i8",
    I16 = "i16",
    I32 = "i32",
    I64 = "i64",
    F32 = "f32",
    F64 = "f64",
    Option = "option",
    List = "list",
    Record = "record",
    DynamicRecord = "dynamicRecord",
    EntityRef = "entityRef",
}

#[wasm_bindgen]
pub struct DataTypeView {
    pub(crate) ty: DataType,
    pub(crate) location: String,
}

#[wasm_bindgen]
impl DataTypeView {
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> DataTypeKind {
        match &self.ty {
            DataType::Bool => DataTypeKind::Bool,
            DataType::Uuid => DataTypeKind::Uuid,
            DataType::String => DataTypeKind::String,
            DataType::U8 => DataTypeKind::U8,
            DataType::U16 => DataTypeKind::U16,
            DataType::U32 => DataTypeKind::U32,
            DataType::U64 => DataTypeKind::U64,
            DataType::I8 => DataTypeKind::I8,
            DataType::I16 => DataTypeKind::I16,
            DataType::I32 => DataTypeKind::I32,
            DataType::I64 => DataTypeKind::I64,
            DataType::F32 => DataTypeKind::F32,
            DataType::F64 => DataTypeKind::F64,
            DataType::Option(_) => DataTypeKind::Option,
            DataType::List(_) => DataTypeKind::List,
            DataType::Record(_) => DataTypeKind::Record,
            DataType::DynamicRecord => DataTypeKind::DynamicRecord,
            DataType::EntityRef { .. } => DataTypeKind::EntityRef,
        }
    }

    /// The wrapped type of a list or optional value.
    #[wasm_bindgen(getter, js_name = elementType)]
    pub fn element_type(&self) -> Option<DataTypeView> {
        match &self.ty {
            DataType::Option(inner) | DataType::List(inner) => Some(self.nested(inner)),
            _ => None,
        }
    }

    #[wasm_bindgen(getter, js_name = recordPath)]
    pub fn record_path(&self) -> Option<SchemaPath> {
        match &self.ty {
            DataType::Record(path) => Some(SchemaPath(path.clone())),
            _ => None,
        }
    }

    #[wasm_bindgen(getter, js_name = referenceData)]
    pub fn reference_data(&self) -> Option<DataTypeView> {
        match &self.ty {
            DataType::EntityRef { data, .. } => data.as_deref().map(|ty| self.nested(ty)),
            _ => None,
        }
    }

    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> Option<AnnotationsView> {
        match &self.ty {
            DataType::EntityRef { annotations, .. } => Some(AnnotationsView(annotations.clone())),
            _ => None,
        }
    }
}

impl DataTypeView {
    fn nested(&self, ty: &DataType) -> Self {
        Self {
            ty: ty.clone(),
            location: self.location.clone(),
        }
    }
}
