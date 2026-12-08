// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Mapping from schema [`DataType`]s to Rust type tokens.

use proc_macro2::TokenStream;
use quent_ref_target::RefTarget;
use quent_schema::{Annotations, DataType, Schema};
use quote::quote;

use crate::{
    Error, Runtime,
    common::{parse_extern_type, relative_root_type, relative_type_path},
};

/// Maximum nesting depth for field types.
///
// This limit is well above any expected practical depth in schemas and leaves
// room for the enclosing schema and provenance objects within the JSON reader's
// recursion budget.
const MAX_TYPE_DEPTH: usize = 42;

/// Maps a schema event or record field's [`DataType`] to Rust type tokens.
///
/// `depth` increases with each recursive call and is limited to
/// [`MAX_TYPE_DEPTH`] to prevent stack overflows from deeply nested schema
/// types supplied from sources likely misbehaving. Pass zero for the initial
/// call.
///
/// `event_runtime` supplies Rust paths to types referenced by the generated
/// code. Extern record types are resolved from `schema`. For example, this can
/// be used to map a schema [`DataType::Uuid`] to
/// either `::quent_instrumentation::Uuid` or `::quent_store::Uuid` depending on
/// the crate using this function.
///
/// # Errors
///
/// Returns [`Error::TypeNestingTooDeep`] when type nesting exceeds
/// [`MAX_TYPE_DEPTH`] or when a referenced record has invalid type binding metadata.
pub fn map_data_type(
    schema: &Schema,
    ty: &DataType,
    depth: usize,
    source_namespace: &[quent_schema::Identifier],
    event_runtime: &Runtime,
) -> Result<TokenStream, Error> {
    if depth > MAX_TYPE_DEPTH {
        return Err(Error::TypeNestingTooDeep {
            max: MAX_TYPE_DEPTH,
        });
    }
    Ok(match ty {
        DataType::Bool => quote! { bool },
        DataType::Uuid => {
            let runtime = &event_runtime.events;
            quote! { #runtime::Uuid }
        }
        DataType::String => quote! { String },
        DataType::U8 => quote! { u8 },
        DataType::U16 => quote! { u16 },
        DataType::U32 => quote! { u32 },
        DataType::U64 => quote! { u64 },
        DataType::I8 => quote! { i8 },
        DataType::I16 => quote! { i16 },
        DataType::I32 => quote! { i32 },
        DataType::I64 => quote! { i64 },
        DataType::F32 => quote! { f32 },
        DataType::F64 => quote! { f64 },
        DataType::Option(inner) => {
            let inner = map_data_type(schema, inner, depth + 1, source_namespace, event_runtime)?;
            quote! { Option<#inner> }
        }
        DataType::List(inner) => {
            let inner = map_data_type(schema, inner, depth + 1, source_namespace, event_runtime)?;
            quote! { Vec<#inner> }
        }
        DataType::Record(path) => {
            let extern_type = schema
                .record(path)
                .map(|record| parse_extern_type(record.path(), record.annotations()))
                .transpose()?
                .flatten();
            match extern_type {
                Some(path) => quote! { #path },
                None => relative_type_path(path, source_namespace, ""),
            }
        }
        DataType::DynamicRecord => {
            let runtime = &event_runtime.events;
            quote! { #runtime::DynamicAttributes }
        }
        DataType::EntityRef { data, annotations } => {
            let target = ref_target_marker(annotations, source_namespace);
            let runtime = &event_runtime.events;
            match data {
                Some(inner) => {
                    let inner =
                        map_data_type(schema, inner, depth + 1, source_namespace, event_runtime)?;
                    quote! { #runtime::EntityRef<#target, #inner> }
                }
                None => quote! { #runtime::EntityRef<#target> },
            }
        }
    })
}

/// Returns the Rust marker type for the entity named by the schema's `ref-target`
/// constraint. Uses `AnyEntity` when no target entity is specified.
fn ref_target_marker(
    annotations: &Annotations,
    source_namespace: &[quent_schema::Identifier],
) -> TokenStream {
    match RefTarget::from_annotations(annotations) {
        Some(entity) => relative_type_path(entity.as_ref(), source_namespace, ""),
        None => relative_root_type("AnyEntity", source_namespace),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quent_constraints::Constraint;
    use quent_ref_target::RefTargetConstraint;
    use quent_schema::DataType;

    #[test]
    fn field_nesting_accepts_42_levels_and_rejects_43() {
        let mut ty = DataType::U8;
        for _ in 0..42 {
            ty = DataType::Option(Box::new(ty));
        }
        let schema = quent_schema::test_utils::schema("M", [], []);
        let runtime = crate::tests::runtime();
        assert!(map_data_type(&schema, &ty, 0, &[], &runtime).is_ok());
        let ty = DataType::Option(Box::new(ty));
        assert!(matches!(
            map_data_type(&schema, &ty, 0, &[], &runtime),
            Err(Error::TypeNestingTooDeep { max: 42 })
        ));
    }

    #[test]
    fn entity_ref_uses_its_ref_target_marker() {
        use quent_schema::builder::AnnotationsBuilder;

        let annotations = AnnotationsBuilder::new()
            .with_constraint(RefTargetConstraint::NAME, Some("Cluster".to_string()));
        let ty = DataType::EntityRef {
            data: Some(Box::new(DataType::U64)),
            annotations: annotations.build().unwrap(),
        };
        let tokens = map_data_type(
            &quent_schema::test_utils::schema("M", [], []),
            &ty,
            0,
            &[],
            &crate::tests::runtime(),
        )
        .unwrap()
        .to_string();
        assert!(tokens.contains("EntityRef < Cluster , u64 >"), "{tokens}");
    }
}
