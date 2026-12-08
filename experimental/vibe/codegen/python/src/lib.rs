// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generates PyO3 bridges and type stubs from a [`quent_schema::Schema`].

mod common;
mod conversion;
mod stubs;

use std::path::Path;

use common::{
    event_arg_ident, is_python_identifier, model_path, path_pascal, path_snake, pretty, py_safe,
    raw_ident, rust_path, to_case,
};
use convert_case::Case;
use proc_macro2::{Span, TokenStream};
use quent_constraints::{Report, validate};
use quent_fsm::{Fsm, FsmConstraint, SEQUENCE_FIELD_NAME};
use quent_ref_target::RefTargetConstraint;
use quent_schema::{Cardinality, Schema};
use quote::{format_ident, quote};
use syn::ext::IdentExt;

pub use quent_schema;

/// Configuration for PyO3 bridge generation.
pub struct Options {
    pub module_name: String,
    pub instrumentation_path: String,
    pub runtime_path: String,
    pub io_path: String,
    pub dynamic_attributes_path: String,
    pub exporters: Exporters,
    /// Rust function that writes a model-specific browser bundle.
    ///
    /// The function must accept input and output [`Path`] references and return
    /// a result whose success value exposes `engine_id`, `context_count`,
    /// `event_count`, `schema_digest`, and `format_version` fields.
    pub browser_bundle_writer: Option<String>,
    /// Expose a model-specific factory for an embedded collector server.
    pub collector_server: bool,
    /// Generate an `<event>_at(timestamp_ns, ...)` variant of each event and
    /// transition method.
    ///
    /// Requires the Rust instrumentation at [`Self::instrumentation_path`] to
    /// be generated with `generate_timestamped_methods` enabled. Disabled by default
    /// because the generated method names can conflict with existing
    /// application methods.
    pub timestamped_methods: bool,
}

/// Exporter constructors generated for a Python module.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Exporters {
    pub ndjson: bool,
    pub msgpack: bool,
    pub postcard: bool,
    pub collector: bool,
}

impl Exporters {
    /// Enables every exporter constructor.
    pub const fn all() -> Self {
        Self {
            ndjson: true,
            msgpack: true,
            postcard: true,
            collector: true,
        }
    }

    const fn any(self) -> bool {
        self.ndjson || self.msgpack || self.postcard || self.collector
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            module_name: "quent_model".to_owned(),
            instrumentation_path: "instrumentation".to_owned(),
            runtime_path: "quent_instrumentation".to_owned(),
            io_path: "quent_io".to_owned(),
            dynamic_attributes_path: "quent_dynamic_attributes".to_owned(),
            exporters: Exporters::default(),
            browser_bundle_writer: None,
            collector_server: false,
            timestamped_methods: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedFile {
    pub name: String,
    pub content: String,
}

#[derive(Debug, thiserror::Error)]
pub enum GenerateError {
    #[error("base schema validation failed: {0}")]
    InvalidSchema(String),
    #[error("reference target validation failed: {0}")]
    InvalidReferenceTarget(String),
    #[error("invalid Rust path `{path}`: {source}")]
    InvalidRustPath { path: String, source: syn::Error },
    #[error("generated Rust source is invalid: {0}")]
    InvalidGeneratedRust(#[from] syn::Error),
    #[error("generated Python name `{name}` is ambiguous")]
    NameCollision { name: String },
    #[error("Python cannot represent {location}: {reason}")]
    UnsupportedType { location: String, reason: String },
    #[error("invalid generator option `{option}`: {reason}")]
    InvalidOption {
        option: &'static str,
        reason: String,
    },
    #[error("failed to write generated bindings: {0}")]
    Io(#[from] std::io::Error),
}

pub fn emit(schema: &Schema, options: &Options) -> Result<Vec<GeneratedFile>, GenerateError> {
    validate_schema(schema)?;
    validate_options(options)?;
    validate_names(schema, options)?;
    validate_types(schema)?;
    let instrumentation = parse_path(&options.instrumentation_path)?;
    let runtime = parse_path(&options.runtime_path)?;
    let io = parse_path(&options.io_path)?;
    let dynamic = parse_path(&options.dynamic_attributes_path)?;
    let browser_bundle_writer = options
        .browser_bundle_writer
        .as_deref()
        .map(parse_path)
        .transpose()?;
    let helpers = helpers(options, &runtime, &dynamic);
    let browser_bundle = browser_bundle_writer.as_ref().map(browser_bundle);
    let context = context(schema, options, &instrumentation, &runtime, &io);
    let entities = schema
        .entities()
        .map(|entity| {
            entity_bindings(
                schema,
                entity,
                &instrumentation,
                &runtime,
                options.timestamped_methods,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let module = module_registration(schema, options);
    let tokens = quote! {
        #[allow(clippy::needless_borrow)]
        mod __quent_pyo3_bridge {
            #helpers
            #browser_bundle
            #context
            #(#entities)*
            #module
        }
    };
    Ok(vec![GeneratedFile {
        name: "pyo3_bridge.rs".to_owned(),
        content: pretty(tokens)?,
    }])
}

pub fn emit_stubs(schema: &Schema, options: &Options) -> Result<Vec<GeneratedFile>, GenerateError> {
    validate_schema(schema)?;
    validate_options(options)?;
    validate_names(schema, options)?;
    validate_types(schema)?;
    Ok(stubs::emit(schema, options))
}

fn validate_schema(schema: &Schema) -> Result<(), GenerateError> {
    let Report {
        base_constraints,
        results: (ref_targets, fsms),
        ..
    } = validate::<(RefTargetConstraint, FsmConstraint)>(schema);
    base_constraints.map_err(|error| GenerateError::InvalidSchema(error.to_string()))?;
    ref_targets.map_err(|error| GenerateError::InvalidReferenceTarget(error.to_string()))?;
    fsms.map_err(|error| GenerateError::InvalidSchema(error.to_string()))
}

fn validate_names(schema: &Schema, options: &Options) -> Result<(), GenerateError> {
    let mut names = [
        "Context",
        "ContextClosedError",
        "DynamicAttributes",
        "DynamicAttributeValue",
        "DynamicValue",
        "EventAlreadyEmittedError",
        "ExporterOptions",
        "HandleConsumedError",
        "InvalidFsmStateError",
        "InvalidFsmTransitionError",
        "Iterable",
        "Mapping",
        "PathLike",
        "QuentError",
        "Sequence",
        "TypeAlias",
        "TypedDict",
        "_uuid",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<std::collections::BTreeSet<_>>();
    let mut references = std::collections::BTreeMap::<String, String>::new();
    if options.collector_server {
        reserve_name(&mut names, "Collector".to_owned())?;
        reserve_name(&mut names, "start_collector".to_owned())?;
    }
    if options.browser_bundle_writer.is_some() {
        reserve_name(&mut names, "BrowserBundleSummary".to_owned())?;
        reserve_name(&mut names, "write_browser_bundle".to_owned())?;
    }
    for record in schema.records() {
        reserve_name(&mut names, format!("{}Dict", path_pascal(record.path())))?;
        validate_python_fields(record.fields().map(|field| field.name().as_ref()))?;
        for field in record.fields() {
            collect_reference_names(field.ty(), &mut references)?;
        }
    }
    for entity in schema.entities() {
        for name in [
            format!("{}Observer", path_pascal(entity.path())),
            format!("{}Handle", path_pascal(entity.path())),
            path_snake(entity.path()),
        ] {
            reserve_name(&mut names, name)?;
        }
        if Fsm::try_from_entity(entity)
            .expect("schema was validated")
            .is_some()
        {
            reserve_name(
                &mut names,
                format!("{}DynamicFsmHandle", path_pascal(entity.path())),
            )?;
            for state in entity.events() {
                reserve_name(
                    &mut names,
                    format!(
                        "{}{}Handle",
                        path_pascal(entity.path()),
                        to_case(state.name(), Case::Pascal),
                    ),
                )?;
            }
        }
        let mut methods = ["id".to_owned()]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        if Fsm::try_from_entity(entity)
            .expect("schema was validated")
            .is_some()
        {
            methods.insert("into_dynamic".to_owned());
            methods.insert("try_into_initial".to_owned());
            methods.extend(
                entity
                    .events()
                    .map(|state| format!("try_into_{}", to_case(state.name(), Case::Snake))),
            );
        }
        for event in entity.events() {
            let method = py_safe(&to_case(event.name(), Case::Snake));
            reserve_name(&mut methods, method.clone())?;
            if options.timestamped_methods {
                reserve_name(
                    &mut methods,
                    py_safe(&format!("{}_at", to_case(event.name(), Case::Snake))),
                )?;
            }
            if event.cardinality() == Cardinality::Once {
                reserve_name(
                    &mut methods,
                    py_safe(&format!("{}_emitted", to_case(event.name(), Case::Snake))),
                )?;
            }
            validate_event_args(
                options
                    .timestamped_methods
                    .then_some("timestamp_ns")
                    .into_iter()
                    .chain(event.fields().map(|field| field.name().as_ref())),
            )?;
            for field in event.fields() {
                collect_reference_names(field.ty(), &mut references)?;
            }
        }
    }
    for name in references.keys() {
        reserve_name(&mut names, name.clone())?;
    }
    Ok(())
}

fn validate_options(options: &Options) -> Result<(), GenerateError> {
    if options.collector_server
        && !(options.exporters.ndjson || options.exporters.msgpack || options.exporters.postcard)
    {
        return Err(GenerateError::InvalidOption {
            option: "collector_server",
            reason: "requires a filesystem exporter constructor".to_owned(),
        });
    }
    if options.module_name.is_empty()
        || options
            .module_name
            .split('.')
            .any(|part| !is_python_identifier(part) || py_safe(part) != part)
    {
        return Err(GenerateError::InvalidOption {
            option: "module_name",
            reason: "expected non-keyword Python identifiers separated by `.`".to_owned(),
        });
    }
    Ok(())
}

fn validate_types(schema: &Schema) -> Result<(), GenerateError> {
    for record in schema.records() {
        for field in record.fields() {
            validate_type(
                field.ty(),
                &format!("record `{}` field `{}`", record.path(), field.name()),
            )?;
        }
    }
    for entity in schema.entities() {
        for event in entity.events() {
            for field in event.fields() {
                validate_type(
                    field.ty(),
                    &format!(
                        "event `{}.{}` field `{}`",
                        entity.path(),
                        event.name(),
                        field.name()
                    ),
                )?;
            }
        }
    }
    Ok(())
}

fn validate_type(ty: &quent_schema::DataType, location: &str) -> Result<(), GenerateError> {
    use quent_schema::DataType;
    match ty {
        DataType::Option(inner) => {
            if matches!(inner.as_ref(), DataType::Option(_)) {
                return Err(GenerateError::UnsupportedType {
                    location: location.to_owned(),
                    reason: "nested options require distinct `None` and `Some(None)` values"
                        .to_owned(),
                });
            }
            validate_type(inner, location)
        }
        DataType::List(inner) => validate_type(inner, location),
        DataType::EntityRef {
            data: Some(data), ..
        } => validate_type(data, location),
        _ => Ok(()),
    }
}

fn validate_python_fields<'a>(names: impl Iterator<Item = &'a str>) -> Result<(), GenerateError> {
    let mut generated = std::collections::BTreeSet::new();
    for name in names {
        reserve_name(&mut generated, py_safe(&to_case(name, Case::Snake)))?;
    }
    Ok(())
}

fn validate_event_args<'a>(names: impl Iterator<Item = &'a str>) -> Result<(), GenerateError> {
    let mut generated = std::collections::BTreeSet::new();
    for name in names {
        reserve_name(&mut generated, event_arg_ident(name).unraw().to_string())?;
    }
    Ok(())
}

fn reserve_name(
    names: &mut std::collections::BTreeSet<String>,
    name: String,
) -> Result<(), GenerateError> {
    if names.insert(name.clone()) {
        Ok(())
    } else {
        Err(GenerateError::NameCollision { name })
    }
}

fn collect_reference_names(
    ty: &quent_schema::DataType,
    names: &mut std::collections::BTreeMap<String, String>,
) -> Result<(), GenerateError> {
    use quent_schema::DataType;
    match ty {
        DataType::Option(inner) | DataType::List(inner) => collect_reference_names(inner, names),
        DataType::EntityRef {
            data: Some(data),
            annotations,
        } => {
            let name = stubs::ref_stub_name(data, annotations);
            let identity = format!(
                "{:?}:{data:?}",
                quent_ref_target::RefTarget::from_annotations(annotations)
            );
            if names
                .get(&name)
                .is_some_and(|existing| existing != &identity)
            {
                return Err(GenerateError::NameCollision { name });
            }
            names.insert(name, identity);
            collect_reference_names(data, names)
        }
        _ => Ok(()),
    }
}

fn parse_path(path: &str) -> Result<syn::Path, GenerateError> {
    syn::parse_str(path).map_err(|source| GenerateError::InvalidRustPath {
        path: path.to_owned(),
        source,
    })
}

fn helpers(options: &Options, runtime: &syn::Path, dynamic: &syn::Path) -> TokenStream {
    let module = raw_ident(
        options
            .module_name
            .rsplit('.')
            .next()
            .unwrap_or(&options.module_name),
    );
    quote! {
        use pyo3::prelude::*;
        use pyo3::types::{
            PyAny, PyBool, PyBoolMethods, PyFloat, PyFloatMethods, PyInt, PyMapping,
            PyMappingMethods, PyModule, PyString, PyStringMethods, PyTuple,
        };

        pyo3::create_exception!(#module, QuentError, pyo3::exceptions::PyException);
        pyo3::create_exception!(#module, EventAlreadyEmittedError, QuentError);
        pyo3::create_exception!(#module, ContextClosedError, QuentError);
        pyo3::create_exception!(#module, HandleConsumedError, QuentError);
        pyo3::create_exception!(#module, InvalidFsmStateError, QuentError);
        pyo3::create_exception!(#module, InvalidFsmTransitionError, QuentError);

        fn __python_uuid(py: Python<'_>, value: #runtime::Uuid) -> PyResult<Py<PyAny>> {
            Ok(py.import("uuid")?
                .getattr("UUID")?
                .call1((value.to_string(),))?
                .unbind())
        }

        fn __extract_uuid(value: &Bound<'_, PyAny>) -> PyResult<#runtime::Uuid> {
            let uuid_type = value.py().import("uuid")?.getattr("UUID")?;
            if !value.is_instance(&uuid_type)? {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "expected uuid.UUID",
                ));
            }
            Ok(#runtime::Uuid::from_u128(value.getattr("int")?.extract()?))
        }

        #[pyclass(name = "DynamicValue", frozen)]
        #[derive(Clone)]
        pub struct PyDynamicValue { inner: #dynamic::DynamicValue }

        #[pymethods]
        impl PyDynamicValue {
            pub fn __repr__(&self) -> String {
                format!("DynamicValue({:?})", self.inner)
            }
            #[staticmethod]
            pub fn u8(value: u8) -> Self {
                Self { inner: #dynamic::DynamicValue::U8(value) }
            }
            #[staticmethod]
            pub fn u16(value: u16) -> Self {
                Self { inner: #dynamic::DynamicValue::U16(value) }
            }
            #[staticmethod]
            pub fn u32(value: u32) -> Self {
                Self { inner: #dynamic::DynamicValue::U32(value) }
            }
            #[staticmethod]
            pub fn u64(value: u64) -> Self {
                Self { inner: #dynamic::DynamicValue::U64(value) }
            }
            #[staticmethod]
            pub fn i8(value: i8) -> Self {
                Self { inner: #dynamic::DynamicValue::I8(value) }
            }
            #[staticmethod]
            pub fn i16(value: i16) -> Self {
                Self { inner: #dynamic::DynamicValue::I16(value) }
            }
            #[staticmethod]
            pub fn i32(value: i32) -> Self {
                Self { inner: #dynamic::DynamicValue::I32(value) }
            }
            #[staticmethod]
            pub fn i64(value: i64) -> Self {
                Self { inner: #dynamic::DynamicValue::I64(value) }
            }
            #[staticmethod]
            pub fn f32(value: f32) -> Self {
                Self { inner: #dynamic::DynamicValue::F32(value) }
            }
            #[staticmethod]
            pub fn f64(value: f64) -> Self {
                Self { inner: #dynamic::DynamicValue::F64(value) }
            }
            #[staticmethod]
            pub fn string(value: String) -> Self {
                Self { inner: #dynamic::DynamicValue::String(value) }
            }
            #[staticmethod]
            pub fn structure(value: &Bound<'_, PyAny>) -> PyResult<Self> {
                Ok(Self {
                    inner: #dynamic::DynamicValue::Struct(__extract_dynamic_struct(value)?),
                })
            }
            #[staticmethod]
            pub fn u8_list(values: Vec<u8>) -> Self {
                Self { inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::U8(values)) }
            }
            #[staticmethod]
            pub fn u16_list(values: Vec<u16>) -> Self {
                Self { inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::U16(values)) }
            }
            #[staticmethod]
            pub fn u32_list(values: Vec<u32>) -> Self {
                Self { inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::U32(values)) }
            }
            #[staticmethod]
            pub fn u64_list(values: Vec<u64>) -> Self {
                Self { inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::U64(values)) }
            }
            #[staticmethod]
            pub fn i8_list(values: Vec<i8>) -> Self {
                Self { inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::I8(values)) }
            }
            #[staticmethod]
            pub fn i16_list(values: Vec<i16>) -> Self {
                Self { inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::I16(values)) }
            }
            #[staticmethod]
            pub fn i32_list(values: Vec<i32>) -> Self {
                Self { inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::I32(values)) }
            }
            #[staticmethod]
            pub fn i64_list(values: Vec<i64>) -> Self {
                Self { inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::I64(values)) }
            }
            #[staticmethod]
            pub fn f32_list(values: Vec<f32>) -> Self {
                Self { inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::F32(values)) }
            }
            #[staticmethod]
            pub fn f64_list(values: Vec<f64>) -> Self {
                Self { inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::F64(values)) }
            }
            #[staticmethod]
            pub fn string_list(values: Vec<String>) -> Self {
                Self { inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::String(values)) }
            }
            #[staticmethod]
            pub fn struct_list(values: &Bound<'_, PyAny>) -> PyResult<Self> {
                let mut output = Vec::new();
                for value in values.try_iter()? {
                    output.push(__extract_dynamic_struct(&value?)?);
                }
                Ok(Self {
                    inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::Struct(output)),
                })
            }
            #[staticmethod]
            pub fn list(values: &Bound<'_, PyAny>) -> PyResult<Self> {
                let mut output = Vec::new();
                for value in values.try_iter()? {
                    let value = value?.extract::<PyRef<'_, PyDynamicValue>>().map_err(|_| {
                        pyo3::exceptions::PyTypeError::new_err(
                            "nested dynamic lists require DynamicValue list elements",
                        )
                    })?;
                    let #dynamic::DynamicValue::List(value) = &value.inner else {
                        return Err(pyo3::exceptions::PyTypeError::new_err(
                            "nested dynamic lists require DynamicValue list elements",
                        ));
                    };
                    output.push(value.clone());
                }
                Ok(Self {
                    inner: #dynamic::DynamicValue::List(#dynamic::DynamicList::List(output)),
                })
            }
        }

        fn __extract_dynamic_struct(
            value: &Bound<'_, PyAny>,
        ) -> PyResult<#dynamic::DynamicStruct> {
            let values = value.cast::<PyMapping>().map_err(|_| {
                pyo3::exceptions::PyTypeError::new_err("expected mapping for dynamic structure")
            })?;
            let mut output = Vec::new();
            for item in values.items()?.iter() {
                let pair = item.cast::<PyTuple>().map_err(|_| {
                    pyo3::exceptions::PyTypeError::new_err(
                        "mapping items must contain key-value pairs",
                    )
                })?;
                let key = pair.get_item(0)?;
                let value = pair.get_item(1)?;
                let key = key.cast::<PyString>()
                    .map_err(|_| pyo3::exceptions::PyTypeError::new_err(
                        "dynamic attribute keys must be strings",
                    ))?
                    .to_str()?
                    .to_owned();
                let value = __extract_dynamic_value(&value).map_err(|error| {
                    pyo3::exceptions::PyTypeError::new_err(format!(
                        "invalid dynamic attribute value for `{key}`: {error}",
                    ))
                })?;
                output.push(#dynamic::DynamicAttribute { key, value });
            }
            Ok(#dynamic::DynamicStruct(output))
        }

        fn __extract_dynamic_value(
            value: &Bound<'_, PyAny>,
        ) -> PyResult<Option<#dynamic::DynamicValue>> {
            if value.is_none() {
                Ok(None)
            } else if let Ok(value) = value.extract::<PyRef<'_, PyDynamicValue>>() {
                Ok(Some(value.inner.clone()))
            } else if let Ok(value) = value.cast::<PyBool>() {
                Ok(Some(#dynamic::DynamicValue::U8(u8::from(value.is_true()))))
            } else if let Ok(value) = value.cast::<PyInt>() {
                if let Ok(value) = value.extract::<i64>() {
                    Ok(Some(#dynamic::DynamicValue::I64(value)))
                } else {
                    Ok(Some(#dynamic::DynamicValue::U64(value.extract::<u64>()?)))
                }
            } else if let Ok(value) = value.cast::<PyFloat>() {
                Ok(Some(#dynamic::DynamicValue::F64(value.value())))
            } else if let Ok(value) = value.cast::<PyString>() {
                Ok(Some(#dynamic::DynamicValue::String(value.to_str()?.to_owned())))
            } else if value.cast::<PyMapping>().is_ok() {
                Ok(Some(#dynamic::DynamicValue::Struct(
                    __extract_dynamic_struct(value)?,
                )))
            } else {
                Err(pyo3::exceptions::PyTypeError::new_err(
                    "expected None, bool, int, float, str, mapping, or DynamicValue",
                ))
            }
        }

        fn __extract_dynamic_attributes(
            value: &Bound<'_, PyAny>,
        ) -> PyResult<#runtime::DynamicAttributes> {
            Ok(#runtime::DynamicAttributes::from(
                __extract_dynamic_struct(value)?.0,
            ))
        }

        #[pyfunction]
        pub fn now_v7(py: Python<'_>) -> PyResult<Py<PyAny>> {
            __python_uuid(py, #runtime::Uuid::now_v7())
        }
        #[pyfunction]
        pub fn nil_uuid(py: Python<'_>) -> PyResult<Py<PyAny>> {
            __python_uuid(py, #runtime::Uuid::nil())
        }
        #[pyfunction]
        pub fn timestamp() -> u64 {
            #runtime::timestamp()
        }
    }
}

fn context(
    schema: &Schema,
    options: &Options,
    instrumentation: &syn::Path,
    runtime: &syn::Path,
    io: &syn::Path,
) -> TokenStream {
    let model = model_path(instrumentation, schema.name());
    let context_ty = quote! { #instrumentation::Context<#model> };
    let module_name = &options.module_name;
    let observer_methods = schema.entities().map(|entity| {
        let method = raw_ident(py_safe(&format!("{}_observer", path_snake(entity.path()))));
        let observer = format_ident!("Py{}Observer", path_pascal(entity.path()));
        let entity_ty = rust_path(instrumentation, entity.path(), "");
        quote! {
            pub fn #method(&self) -> PyResult<#observer> {
                let context = self.inner.as_ref().ok_or_else(|| {
                    ContextClosedError::new_err(
                        format!("`{}` context is closed", #module_name),
                    )
                })?;
                Ok(#observer { inner: context.observer::<#entity_ty>() })
            }
        }
    });
    let option_variant = options
        .exporters
        .any()
        .then(|| quote! { Options(#io::ExporterOptions), });
    let option_match = options.exporters.any().then(|| {
        quote! { Some(ExporterKind::Options(options)) => <#context_ty>::try_new(options.clone()), }
    });
    let mut exporter_methods = Vec::new();
    if options.exporters.ndjson {
        exporter_methods.push(quote! {
            #[staticmethod]
            pub fn ndjson(output_dir: std::path::PathBuf) -> Self {
                Self::filesystem(#io::FileSystemFormat::Ndjson, output_dir)
            }
        });
    }
    if options.exporters.msgpack {
        exporter_methods.push(quote! {
            #[staticmethod]
            pub fn msgpack(output_dir: std::path::PathBuf) -> Self {
                Self::filesystem(#io::FileSystemFormat::Msgpack, output_dir)
            }
        });
    }
    if options.exporters.postcard {
        exporter_methods.push(quote! {
            #[staticmethod]
            pub fn postcard(output_dir: std::path::PathBuf) -> Self {
                Self::filesystem(#io::FileSystemFormat::Postcard, output_dir)
            }
        });
    }
    if options.exporters.collector {
        exporter_methods.push(quote! {
            #[staticmethod]
            pub fn collector(address: String) -> PyResult<Self> {
                let options = #io::CollectorExporterOptions::try_new(&address)
                    .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?;
                Ok(Self { inner: ExporterKind::Options(
                    #io::ExporterOptions::Collector(options),
                ) })
            }
        });
    }
    let filesystem_helper = (options.exporters.ndjson
        || options.exporters.msgpack
        || options.exporters.postcard)
        .then(|| {
            quote! {
                fn filesystem(format: #io::FileSystemFormat, output_dir: std::path::PathBuf) -> Self {
                    Self { inner: ExporterKind::Options(#io::ExporterOptions::FileSystem(
                        #io::FileSystemExporterOptions::new(format, output_dir),
                    )) }
                }
            }
        });
    let exporter_py_methods = (!exporter_methods.is_empty()).then(|| {
        quote! {
            #[pymethods]
            impl PyExporterOptions {
                #(#exporter_methods)*
            }
        }
    });
    let collector_start = options.collector_server.then(|| {
        quote! {
            #[pyfunction]
            #[pyo3(signature = (output, *, bind_address = "127.0.0.1:0", advertised_host = None))]
            pub fn start_collector(
                output: PyRef<'_, PyExporterOptions>,
                bind_address: &str,
                advertised_host: Option<&str>,
            ) -> PyResult<::quent_collector_python::Collector> {
                let output = match &output.inner {
                    ExporterKind::Options(#io::ExporterOptions::FileSystem(options)) => {
                        #io::ExporterOptions::FileSystem(options.clone())
                    }
                    _ => return Err(pyo3::exceptions::PyValueError::new_err(
                        "collector output must be a filesystem exporter",
                    )),
                };
                ::quent_collector_python::Collector::start(
                    bind_address,
                    advertised_host,
                    move |id| <#context_ty>::try_with_id(id, output.clone())
                        .map_err(|error| error.to_string()),
                )
            }
        }
    });
    quote! {
        #[allow(dead_code)]
        enum ExporterKind { Noop, #option_variant }

        /// Configures the exporter used by a telemetry context.
        #[pyclass(name = "ExporterOptions", frozen)]
        pub struct PyExporterOptions { inner: ExporterKind }

        impl PyExporterOptions {
            #filesystem_helper
        }

        #exporter_py_methods
        #collector_start

        /// Owns observer factories for one telemetry context.
        #[pyclass(name = "Context")]
        pub struct PyContext { inner: Option<#context_ty> }

        #[pymethods]
        impl PyContext {
            #[new]
            #[pyo3(signature = (options=None))]
            pub fn new(options: Option<PyRef<'_, PyExporterOptions>>) -> PyResult<Self> {
                let result = match options.as_deref().map(|options| &options.inner) {
                    None | Some(ExporterKind::Noop) => <#context_ty>::try_new(#runtime::Noop),
                    #option_match
                };
                let inner = result.map_err(|error| {
                    QuentError::new_err(error.to_string())
                })?;
                Ok(Self { inner: Some(inner) })
            }
            #[getter]
            pub fn id(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
                let context = self.inner.as_ref().ok_or_else(|| {
                    ContextClosedError::new_err(format!("`{}` context is closed", #module_name))
                })?;
                __python_uuid(py, context.id())
            }
            #[getter]
            pub fn closed(&self) -> bool { self.inner.is_none() }
            pub fn __repr__(&self) -> String {
                match self.inner.as_ref() {
                    Some(context) => format!("Context(id='{}', closed=False)", context.id()),
                    None => "Context(closed=True)".to_owned(),
                }
            }
            /// Prevents this context from creating additional observers.
            ///
            /// Existing observers and handles remain usable and retain the exporter.
            pub fn close(&mut self) { self.inner.take(); }
            pub fn __enter__(slf: PyRefMut<'_, Self>) -> PyRefMut<'_, Self> { slf }
            pub fn __exit__(
                &mut self,
                _exc_type: &Bound<'_, PyAny>,
                _exc_value: &Bound<'_, PyAny>,
                _traceback: &Bound<'_, PyAny>,
            ) { self.close(); }
            #(#observer_methods)*
        }
    }
}

fn entity_bindings(
    schema: &Schema,
    entity: &quent_schema::Entity,
    instrumentation: &syn::Path,
    runtime: &syn::Path,
    timestamped: bool,
) -> Result<TokenStream, GenerateError> {
    if let Some(fsm) = Fsm::try_from_entity(entity)
        .map_err(|error| GenerateError::InvalidSchema(error.to_string()))?
    {
        return fsm_entity_bindings(schema, entity, &fsm, instrumentation, runtime, timestamped);
    }

    let name = path_pascal(entity.path());
    let observer = format_ident!("Py{name}Observer");
    let handle = format_ident!("Py{name}Handle");
    let observer_export = format!("{name}Observer");
    let handle_export = format!("{name}Handle");
    let entity_ty = rust_path(instrumentation, entity.path(), "");
    let (methods, helpers): (Vec<_>, Vec<_>) = entity
        .events()
        .map(|event| {
            let (receiver, error) = match event.cardinality() {
                Cardinality::Once => (quote! { &mut self }, quote! { EventAlreadyEmittedError }),
                Cardinality::Multi => (quote! { &self }, quote! { QuentError }),
            };
            let (event_method, helper) = event_methods(
                schema,
                event,
                false,
                timestamped,
                instrumentation,
                runtime,
                receiver,
                quote! { PyResult<()> },
                quote! { self.inner },
                |call| {
                    quote! {
                        let result = #call;
                        result.map_err(|error| #error::new_err(error.to_string()))
                    }
                },
            )?;
            let emitted = (event.cardinality() == Cardinality::Once).then(|| {
                let emitted = raw_ident(py_safe(&format!(
                    "{}_emitted",
                    to_case(event.name(), Case::Snake)
                )));
                let model_emitted =
                    raw_ident(format!("{}_emitted", to_case(event.name(), Case::Snake)));
                quote! {
                    pub fn #emitted(&self) -> bool { self.inner.#model_emitted() }
                }
            });
            Ok::<_, GenerateError>((quote! { #event_method #emitted }, helper))
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .unzip();
    Ok(quote! {
        /// Creates handles for this entity type.
        #[pyclass(name = #observer_export)]
        pub struct #observer { inner: #instrumentation::Observer<#entity_ty> }

        #[pymethods]
        impl #observer {
            #[pyo3(signature = (id=None))]
            pub fn handle(&self, id: Option<&Bound<'_, PyAny>>) -> PyResult<#handle> {
                let inner = match id {
                    Some(id) => self.inner.handle_with_id(__extract_uuid(id)?),
                    None => self.inner.handle(),
                };
                Ok(#handle { inner })
            }
        }

        /// Emits events for one entity instance.
        #[pyclass(name = #handle_export)]
        pub struct #handle { inner: #instrumentation::Handle<#entity_ty> }

        impl #handle {
            fn raw_uuid(&self) -> PyResult<#runtime::Uuid> { Ok(self.inner.id()) }
            #(#helpers)*
        }

        #[pymethods]
        impl #handle {
            #[getter]
            pub fn id(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
                __python_uuid(py, self.raw_uuid()?)
            }
            pub fn __repr__(&self) -> String {
                format!("{}(id='{}')", #handle_export, self.inner.id())
            }
            #(#methods)*
        }
    })
}

fn fsm_entity_bindings(
    schema: &Schema,
    entity: &quent_schema::Entity,
    fsm: &Fsm,
    instrumentation: &syn::Path,
    runtime: &syn::Path,
    timestamped: bool,
) -> Result<TokenStream, GenerateError> {
    let name = path_pascal(entity.path());
    let observer = format_ident!("Py{name}Observer");
    let initial_handle = format_ident!("Py{name}Handle");
    let dynamic_handle = format_ident!("Py{name}DynamicFsmHandle");
    let observer_export = format!("{name}Observer");
    let initial_handle_export = format!("{name}Handle");
    let dynamic_handle_export = format!("{name}DynamicFsmHandle");
    let entity_ty = rust_path(instrumentation, entity.path(), "");
    let modules = entity
        .path()
        .namespace()
        .iter()
        .map(|part| raw_ident(to_case(part, Case::Snake)));
    let state_module = raw_ident(format!(
        "{}_state",
        to_case(entity.path().name(), Case::Snake)
    ));
    let state_module = quote! { #instrumentation::#(#modules::)*#state_module };
    let initial_event = entity
        .event(fsm.initial_state())
        .expect("validated FSM initial state");
    let initial_target = fsm_state_handle_ident(entity, initial_event.name());
    let (initial_method, initial_helper) = fsm_transition_method(
        schema,
        initial_event,
        &initial_target,
        instrumentation,
        runtime,
        timestamped,
    )?;

    let state_classes = entity
        .events()
        .map(|state| {
            let handle = fsm_state_handle_ident(entity, state.name());
            let handle_export = format!(
                "{}{}Handle",
                path_pascal(entity.path()),
                to_case(state.name(), Case::Pascal),
            );
            let marker = raw_ident(to_case(state.name(), Case::Pascal));
            let (methods, helpers): (Vec<_>, Vec<_>) = fsm
                .transitions()
                .iter()
                .filter(|transition| transition.source() == state.name())
                .map(|transition| {
                    let target_event = entity
                        .event(transition.target())
                        .expect("validated FSM transition target");
                    let target = fsm_state_handle_ident(entity, target_event.name());
                    fsm_transition_method(
                        schema,
                        target_event,
                        &target,
                        instrumentation,
                        runtime,
                        timestamped,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .unzip();
            let state_name = state.name().to_string();
            let into_dynamic = fsm_into_dynamic_method(&dynamic_handle);
            Ok::<_, GenerateError>(quote! {
                /// Represents one FSM entity in this state.
                #[pyclass(name = #handle_export)]
                pub struct #handle {
                    inner: Option<#instrumentation::FsmHandle<#entity_ty, #state_module::#marker>>,
                }

                impl #handle {
                    fn raw_uuid(&self) -> PyResult<#runtime::Uuid> {
                        self.inner
                            .as_ref()
                            .map(|inner| inner.id())
                            .ok_or_else(|| HandleConsumedError::new_err("FSM handle was consumed"))
                    }
                    #(#helpers)*
                }

                #[pymethods]
                impl #handle {
                    #[getter]
                    pub fn id(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
                        __python_uuid(py, self.raw_uuid()?)
                    }
                    pub fn __repr__(&self) -> String {
                        match self.inner.as_ref() {
                            Some(inner) => format!(
                                "{}(id='{}', state='{}')",
                                #handle_export,
                                inner.id(),
                                #state_name,
                            ),
                            None => format!("{}(consumed=True)", #handle_export),
                        }
                    }
                    #into_dynamic
                    #(#methods)*
                }
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (dynamic_methods, dynamic_helpers): (Vec<_>, Vec<_>) = entity
        .events()
        .map(|event| {
            fsm_dynamic_transition_method(schema, event, instrumentation, runtime, timestamped)
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .unzip();
    let initial_try_into = fsm_dynamic_try_into_method(
        raw_ident("try_into_initial"),
        &initial_handle,
        quote! { () },
    );
    let dynamic_try_into_methods = entity.events().map(|state| {
        let method = raw_ident(format!("try_into_{}", to_case(state.name(), Case::Snake)));
        let target = fsm_state_handle_ident(entity, state.name());
        let marker = raw_ident(to_case(state.name(), Case::Pascal));
        fsm_dynamic_try_into_method(method, &target, quote! { #state_module::#marker })
    });
    let initial_into_dynamic = fsm_into_dynamic_method(&dynamic_handle);

    Ok(quote! {
        /// Creates handles for this FSM entity type.
        #[pyclass(name = #observer_export)]
        pub struct #observer { inner: #instrumentation::Observer<#entity_ty> }

        #[pymethods]
        impl #observer {
            #[pyo3(signature = (id=None))]
            pub fn handle(&self, id: Option<&Bound<'_, PyAny>>) -> PyResult<#initial_handle> {
                let inner = match id {
                    Some(id) => self.inner.handle_with_id(__extract_uuid(id)?),
                    None => self.inner.handle(),
                };
                Ok(#initial_handle { inner: Some(inner) })
            }
        }

        /// Starts one FSM entity instance.
        #[pyclass(name = #initial_handle_export)]
        pub struct #initial_handle {
            inner: Option<#instrumentation::FsmHandle<#entity_ty>>,
        }

        impl #initial_handle {
            fn raw_uuid(&self) -> PyResult<#runtime::Uuid> {
                self.inner
                    .as_ref()
                    .map(|inner| inner.id())
                    .ok_or_else(|| HandleConsumedError::new_err("FSM handle was consumed"))
            }
            #initial_helper
        }

        #[pymethods]
        impl #initial_handle {
            #[getter]
            pub fn id(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
                __python_uuid(py, self.raw_uuid()?)
            }
            pub fn __repr__(&self) -> String {
                match self.inner.as_ref() {
                    Some(inner) => format!("{}(id='{}')", #initial_handle_export, inner.id()),
                    None => format!("{}(consumed=True)", #initial_handle_export),
                }
            }
            #initial_into_dynamic
            #initial_method
        }

        #(#state_classes)*

        /// Represents an FSM entity whose state is checked at runtime.
        #[pyclass(name = #dynamic_handle_export)]
        pub struct #dynamic_handle {
            inner: Option<#instrumentation::DynamicFsmHandle<#entity_ty>>,
        }

        impl #dynamic_handle {
            fn raw_uuid(&self) -> PyResult<#runtime::Uuid> {
                self.inner
                    .as_ref()
                    .map(|inner| inner.id())
                    .ok_or_else(|| HandleConsumedError::new_err("FSM handle was consumed"))
            }
            #(#dynamic_helpers)*
        }

        #[pymethods]
        impl #dynamic_handle {
            #[getter]
            pub fn id(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
                __python_uuid(py, self.raw_uuid()?)
            }
            pub fn __repr__(&self) -> String {
                match self.inner.as_ref() {
                    Some(inner) => format!(
                        "{}(id='{}', state='{:?}')",
                        #dynamic_handle_export,
                        inner.id(),
                        inner.state(),
                    ),
                    None => format!("{}(consumed=True)", #dynamic_handle_export),
                }
            }
            #initial_try_into
            #(#dynamic_try_into_methods)*
            #(#dynamic_methods)*
        }
    })
}

fn fsm_into_dynamic_method(target_handle: &syn::Ident) -> TokenStream {
    quote! {
        /// Converts this typestate handle into a dynamic-state FSM handle.
        pub fn into_dynamic(mut slf: PyRefMut<'_, Self>) -> PyResult<#target_handle> {
            let inner = slf.inner.take().ok_or_else(|| {
                HandleConsumedError::new_err("FSM handle was consumed")
            })?;
            Ok(#target_handle { inner: Some(inner.into_dynamic()) })
        }
    }
}

fn fsm_dynamic_try_into_method(
    method: syn::Ident,
    target_handle: &syn::Ident,
    state: TokenStream,
) -> TokenStream {
    quote! {
        /// Converts this dynamic-state handle into the requested typestate handle.
        pub fn #method(mut slf: PyRefMut<'_, Self>) -> PyResult<#target_handle> {
            let inner = slf.inner.take().ok_or_else(|| {
                HandleConsumedError::new_err("FSM handle was consumed")
            })?;
            match inner.try_into::<#state>() {
                Ok(inner) => Ok(#target_handle { inner: Some(inner) }),
                Err(error) => {
                    let message = error.to_string();
                    slf.inner = Some(error.into_handle());
                    Err(InvalidFsmStateError::new_err(message))
                }
            }
        }
    }
}

fn fsm_dynamic_transition_method(
    schema: &Schema,
    event: &quent_schema::Event,
    instrumentation: &syn::Path,
    runtime: &syn::Path,
    timestamped: bool,
) -> Result<(TokenStream, TokenStream), GenerateError> {
    event_methods(
        schema,
        event,
        true,
        timestamped,
        instrumentation,
        runtime,
        quote! { &mut self },
        quote! { PyResult<()> },
        quote! { inner },
        |call| {
            quote! {
                let inner = self.inner
                    .as_mut()
                    .ok_or_else(|| HandleConsumedError::new_err("FSM handle was consumed"))?;
                let result = #call;
                result.map_err(|error| InvalidFsmTransitionError::new_err(error.to_string()))
            }
        },
    )
}

fn fsm_state_handle_ident(
    entity: &quent_schema::Entity,
    state: &quent_schema::Identifier,
) -> syn::Ident {
    format_ident!(
        "Py{}{}Handle",
        path_pascal(entity.path()),
        to_case(state, Case::Pascal),
    )
}

fn fsm_transition_method(
    schema: &Schema,
    event: &quent_schema::Event,
    target_handle: &syn::Ident,
    instrumentation: &syn::Path,
    runtime: &syn::Path,
    timestamped: bool,
) -> Result<(TokenStream, TokenStream), GenerateError> {
    event_methods(
        schema,
        event,
        true,
        timestamped,
        instrumentation,
        runtime,
        quote! { &mut self },
        quote! { PyResult<#target_handle> },
        quote! { inner },
        |call| {
            quote! {
                let inner = self.inner.take().ok_or_else(|| {
                    HandleConsumedError::new_err("FSM handle was consumed")
                })?;
                Ok(#target_handle { inner: Some(#call) })
            }
        },
    )
}

/// Generates a Python event method and, when `timestamped`, its `_at`
/// counterpart, returned with the private helper they delegate to.
///
/// The helper belongs outside `#[pymethods]` so Python cannot call it. It
/// converts the Python arguments and passes `dispatch` the expression calling
/// the model method on `target`, selected by the optional timestamp when
/// `timestamped`.
#[allow(clippy::too_many_arguments)]
fn event_methods(
    schema: &Schema,
    event: &quent_schema::Event,
    skip_sequence: bool,
    timestamped: bool,
    instrumentation: &syn::Path,
    runtime: &syn::Path,
    receiver: TokenStream,
    output: TokenStream,
    target: TokenStream,
    dispatch: impl FnOnce(TokenStream) -> TokenStream,
) -> Result<(TokenStream, TokenStream), GenerateError> {
    let name = to_case(event.name(), Case::Snake);
    let model_method = raw_ident(name.clone());
    let model_method_at = raw_ident(format!("{name}_at"));
    let method = raw_ident(py_safe(&name));
    let method_at = raw_ident(py_safe(&format!("{name}_at")));
    let helper = raw_ident(format!("_emit_{name}"));
    let fields = event
        .fields()
        .filter(|field| !skip_sequence || field.name() != SEQUENCE_FIELD_NAME)
        .collect::<Vec<_>>();
    let args = fields
        .iter()
        .map(|field| event_arg_ident(field.name()))
        .collect::<Vec<_>>();
    let params = args
        .iter()
        .map(|arg| quote! { #arg: &Bound<'_, PyAny> })
        .collect::<Vec<_>>();
    let bindings = fields
        .iter()
        .zip(&args)
        .map(|(field, arg)| {
            let value = conversion::convert(
                schema,
                field.ty(),
                quote! { #arg },
                instrumentation,
                runtime,
            )?;
            Ok::<_, GenerateError>(quote! { let #arg = #value; })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let signature = (!args.is_empty()).then(|| {
        quote! { #[pyo3(signature = (*, #(#args),*))] }
    });
    let signature_at = (!args.is_empty()).then(|| {
        quote! { #[pyo3(signature = (timestamp_ns, *, #(#args),*))] }
    });
    let timestamp_docs = if skip_sequence {
        "Emit this transition at an absolute Unix-epoch nanosecond timestamp. \
         The value must share a time domain with the other events in the trace \
         and must not precede this instance's previous transition; equal \
         timestamps are valid. Quent stores the value unchanged and does not \
         validate or correct it."
    } else {
        "Emit this event at an absolute Unix-epoch nanosecond timestamp. The \
         value must share a time domain with the other events in the trace. \
         Quent stores the value unchanged and does not validate or correct it."
    };
    let (call, timestamp_param, untimestamped_arg) = if timestamped {
        (
            quote! {
                match timestamp_ns {
                    Some(timestamp_ns) => #target.#model_method_at(timestamp_ns, #(#args),*),
                    None => #target.#model_method(#(#args),*),
                }
            },
            Some(quote! { timestamp_ns: Option<u64>, }),
            Some(quote! { None, }),
        )
    } else {
        (quote! { #target.#model_method(#(#args),*) }, None, None)
    };
    let call = dispatch(call);
    let timestamped_method = timestamped.then(|| {
        quote! {
            #signature_at
            #[doc = #timestamp_docs]
            #[allow(clippy::too_many_arguments)]
            pub fn #method_at(#receiver, timestamp_ns: u64, #(#params),*) -> #output {
                self.#helper(Some(timestamp_ns), #(#args),*)
            }
        }
    });
    let methods = quote! {
        #signature
        #[allow(clippy::too_many_arguments)]
        pub fn #method(#receiver, #(#params),*) -> #output {
            self.#helper(#untimestamped_arg #(#args),*)
        }

        #timestamped_method
    };
    let helper = quote! {
        #[allow(clippy::too_many_arguments)]
        fn #helper(#receiver, #timestamp_param #(#params),*) -> #output {
            #(#bindings)*
            #call
        }
    };
    Ok((methods, helper))
}

fn module_registration(schema: &Schema, options: &Options) -> TokenStream {
    let rust_name = raw_ident(options.module_name.replace('.', "_"));
    let export_name = options
        .module_name
        .rsplit('.')
        .next()
        .unwrap_or(&options.module_name);
    let export_name = syn::LitStr::new(export_name, Span::call_site());
    let observers = schema
        .entities()
        .map(|entity| format_ident!("Py{}Observer", path_pascal(entity.path())));
    let handles = schema.entities().flat_map(|entity| {
        let mut handles = vec![format_ident!("Py{}Handle", path_pascal(entity.path()))];
        if Fsm::try_from_entity(entity)
            .expect("schema was validated")
            .is_some()
        {
            handles.push(format_ident!(
                "Py{}DynamicFsmHandle",
                path_pascal(entity.path())
            ));
            handles.extend(
                entity
                    .events()
                    .map(|state| fsm_state_handle_ident(entity, state.name())),
            );
        }
        handles
    });
    let collector_registration = options.collector_server.then(|| {
        quote! {
            module.add_class::<::quent_collector_python::Collector>()?;
            module.add_function(wrap_pyfunction!(start_collector, module)?)?;
        }
    });
    let browser_bundle_registration = options.browser_bundle_writer.as_ref().map(|_| {
        quote! {
            module.add_function(wrap_pyfunction!(write_browser_bundle, module)?)?;
        }
    });
    quote! {
        #[pymodule(name = #export_name)]
        pub fn #rust_name(module: &Bound<'_, PyModule>) -> PyResult<()> {
            module.add("QuentError", module.py().get_type::<QuentError>())?;
            module.add(
                "EventAlreadyEmittedError",
                module.py().get_type::<EventAlreadyEmittedError>(),
            )?;
            module.add(
                "ContextClosedError",
                module.py().get_type::<ContextClosedError>(),
            )?;
            module.add(
                "HandleConsumedError",
                module.py().get_type::<HandleConsumedError>(),
            )?;
            module.add(
                "InvalidFsmStateError",
                module.py().get_type::<InvalidFsmStateError>(),
            )?;
            module.add(
                "InvalidFsmTransitionError",
                module.py().get_type::<InvalidFsmTransitionError>(),
            )?;
            module.add_function(wrap_pyfunction!(now_v7, module)?)?;
            module.add_function(wrap_pyfunction!(nil_uuid, module)?)?;
            module.add_function(wrap_pyfunction!(timestamp, module)?)?;
            module.add_class::<PyDynamicValue>()?;
            module.add_class::<PyExporterOptions>()?;
            module.add_class::<PyContext>()?;
            #collector_registration
            #browser_bundle_registration
            #(module.add_class::<#observers>()?;)*
            #(module.add_class::<#handles>()?;)*
            Ok(())
        }
    }
}

fn browser_bundle(writer: &syn::Path) -> TokenStream {
    quote! {
        #[pyfunction]
        fn write_browser_bundle(
            py: Python<'_>,
            input: ::std::path::PathBuf,
            output: ::std::path::PathBuf,
        ) -> PyResult<Py<pyo3::types::PyDict>> {
            let (engine_id, context_count, event_count, schema_digest, format_version) =
                py.detach(move || {
                    #writer(&input, &output)
                        .map(|summary| (
                            summary.engine_id.to_string(),
                            summary.context_count,
                            summary.event_count,
                            summary.schema_digest,
                            summary.format_version,
                        ))
                        .map_err(|error| error.to_string())
                })
                .map_err(pyo3::exceptions::PyRuntimeError::new_err)?;
            let summary = pyo3::types::PyDict::new(py);
            summary.set_item("engine_id", engine_id)?;
            summary.set_item("context_count", context_count)?;
            summary.set_item("event_count", event_count)?;
            summary.set_item("schema_digest", schema_digest)?;
            summary.set_item("format_version", format_version)?;
            Ok(summary.unbind())
        }
    }
}

pub fn write_generated_files(
    files: &[GeneratedFile],
    directory: impl AsRef<Path>,
) -> Result<(), GenerateError> {
    for file in files {
        let path = directory.as_ref().join(&file.name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, &file.content)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
