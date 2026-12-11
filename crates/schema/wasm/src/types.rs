// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0
use quent_schema::DataType;
use wasm_bindgen::prelude::*;

use crate::{AnnotationsView, FieldView, SchemaPath, annotations::Owner};

/// Identifies the kind of value described by a schema data type.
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

/// A schema data type and any nested element type, record path, or reference
/// data it describes.
#[derive(Clone)]
#[wasm_bindgen]
pub struct DataTypeView {
    pub(crate) field: FieldView,
    pub(crate) depth: usize,
}

#[wasm_bindgen]
impl DataTypeView {
    /// The kind of value this type represents.
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> DataTypeKind {
        match self.inner() {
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
        match self.inner() {
            DataType::Option(_) | DataType::List(_) => Some(self.nested()),
            _ => None,
        }
    }

    /// The absolute path when this type refers to a named record.
    #[wasm_bindgen(getter, js_name = recordPath)]
    pub fn record_path(&self) -> Option<SchemaPath> {
        match self.inner() {
            DataType::Record(path) => Some(SchemaPath(path.clone())),
            _ => None,
        }
    }

    /// The type of data carried by an entity reference, if present.
    #[wasm_bindgen(getter, js_name = referenceData)]
    pub fn reference_data(&self) -> Option<DataTypeView> {
        match self.inner() {
            DataType::EntityRef { data, .. } => data.as_ref().map(|_| self.nested()),
            _ => None,
        }
    }

    /// Annotations on an entity reference, if applicable.
    #[wasm_bindgen(getter)]
    pub fn annotations(&self) -> Option<AnnotationsView> {
        match self.inner() {
            DataType::EntityRef { .. } => Some(AnnotationsView(Owner::Reference(self.clone()))),
            _ => None,
        }
    }
}

impl DataTypeView {
    pub(crate) fn inner(&self) -> &DataType {
        let mut ty = self.field.inner().ty();
        for _ in 0..self.depth {
            ty = match ty {
                DataType::Option(inner) | DataType::List(inner) => inner,
                DataType::EntityRef {
                    data: Some(inner), ..
                } => inner,
                _ => unreachable!("nested view is only constructed for an existing child type"),
            };
        }
        ty
    }

    fn nested(&self) -> Self {
        Self {
            field: self.field.clone(),
            depth: self.depth + 1,
        }
    }
}
