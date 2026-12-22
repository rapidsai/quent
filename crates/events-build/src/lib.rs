// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generates event payloads, records, entity markers, and model types from Quent schemas.

pub mod common;
pub mod data_type;
mod events;
mod model;
pub mod namespace;
mod records;
#[cfg(test)]
mod tests;

use proc_macro2::TokenStream;
use quent_constraints::{BaseConstraintsError, Report};
use quent_ref_target::{RefTargetConstraint, RefTargetError};
use quent_schema::{Identifier, Path, Schema};
use quote::quote;

/// Validates base and reference-target constraints and returns unregistered constraint names.
///
/// # Errors
///
/// Returns an error when base schema or reference-target validation fails.
pub fn validate_schema(schema: &Schema) -> Result<Vec<String>, Error> {
    let Report {
        base_constraints,
        unregistered_constraints,
        results,
    } = quent_constraints::validate::<(RefTargetConstraint,)>(schema);
    base_constraints?;
    let (ref_target,) = results;
    ref_target?;
    Ok(unregistered_constraints)
}

/// Returns event types using runtime paths supplied by the calling generator.
///
/// # Errors
///
/// Returns validation or type-generation errors.
pub fn generate_str(schema: &Schema, opts: &Options, runtime: &Runtime) -> Result<String, Error> {
    validate_schema(schema)?;
    generate_str_unvalidated(schema, opts, runtime)
}

/// Generates declarations for one schema namespace using the supplied runtime paths.
///
/// # Errors
///
/// Returns an error for invalid derives, excessive nesting in a schema event
/// or record field's type, or schema names that generate the same Rust
/// identifier. For the root namespace, this function also returns an error in
/// the unexpected event that the schema cannot be encoded for embedding in the
/// generated code.
pub fn generate_namespace(
    schema: &Schema,
    opts: &Options,
    namespace: &namespace::Namespace<'_>,
    runtime: &Runtime,
) -> Result<NamespaceCode, Error> {
    let model = namespace.path().is_empty().then(|| {
        (
            DeclarationKind::Model,
            schema.name(),
            common::type_ident(schema.name()),
        )
    });
    let combined = model::emits_combined_event(opts, namespace).then(|| {
        let (kind, name) = match namespace.path().last() {
            Some(name) => (DeclarationKind::Namespace, name),
            None => (DeclarationKind::Model, schema.name()),
        };
        (kind, name, model::event_ident(schema, namespace))
    });
    common::check_unique_generated_idents(
        model
            .into_iter()
            .chain(namespace.records().iter().map(|record| {
                (
                    DeclarationKind::Record,
                    record.path().name(),
                    common::type_ident(record.path().name()),
                )
            }))
            .chain(namespace.entities().iter().map(|entity| {
                (
                    DeclarationKind::Entity,
                    entity.path().name(),
                    common::type_ident(entity.path().name()),
                )
            }))
            .chain(namespace.entities().iter().map(|entity| {
                (
                    DeclarationKind::Entity,
                    entity.path().name(),
                    events::entity_event_ident(entity),
                )
            }))
            .chain(combined),
        || NameScope::Types {
            namespace: namespace.path().to_vec(),
        },
    )?;
    common::check_unique_idents(
        namespace
            .children()
            .iter()
            .filter_map(|child| child.path().last())
            .map(|segment| (DeclarationKind::Namespace, segment)),
        common::module_ident,
        || NameScope::Modules {
            namespace: namespace.path().to_vec(),
        },
    )?;
    let records = namespace
        .records()
        .iter()
        .map(|record| records::record_struct(record, opts, runtime))
        .collect::<Result<Vec<_>, _>>()?;
    let events = namespace
        .entities()
        .iter()
        .map(|entity| events::entity_event_payload_enum(entity, opts, runtime))
        .collect::<Result<Vec<_>, _>>()?;
    let markers = namespace
        .entities()
        .iter()
        .map(|entity| events::entity_types(entity, runtime));
    let model = model::generate(schema, namespace, opts, runtime)?;
    Ok(NamespaceCode {
        declarations: quote! { #(#records)* #(#events)* #(#markers)* },
        model,
    })
}

/// Options controlling event type generation.
pub struct Options {
    /// Derive [`Debug`](std::fmt::Debug) on generated event and record types.
    pub debug: bool,

    /// Derive `serde::Serialize` and `serde::Deserialize` on generated event
    /// and record types.
    ///
    pub serde: bool,

    /// Derives applied to every generated event payload enum.
    ///
    /// Use [`Self::debug`] and [`Self::serde`] for the built-in derives.
    pub event_derives: &'static [&'static str],

    /// Derives applied to every generated record struct.
    ///
    /// Use [`Self::debug`] and [`Self::serde`] for the built-in derives.
    pub record_derives: &'static [&'static str],

    /// Emit model-wide combined event enums and implement the combined
    /// capability for the generated model.
    ///
    /// No namespace enum is emitted without entity events, except at the root.
    pub combined_event: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            debug: true,
            serde: false,
            event_derives: Default::default(),
            record_derives: Default::default(),
            combined_event: false,
        }
    }
}

/// An error from validating or generating event types.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("base schema validation failed: {0}")]
    InvalidSchema(#[from] BaseConstraintsError),
    #[error("reference-target validation failed: {0}")]
    InvalidRefTarget(#[from] RefTargetError),
    #[error("invalid derive path {derive:?}")]
    InvalidDerive { derive: String, source: syn::Error },
    #[error("generated code did not form a valid Rust file")]
    InvalidGeneratedCode(#[source] syn::Error),
    #[error("field type nesting exceeds the maximum depth of {max}")]
    TypeNestingTooDeep { max: usize },
    #[error("{scope}: {first} and {second} both generate the Rust name `{generated}`")]
    NameCollision {
        /// Where the colliding names are declared.
        scope: Box<NameScope>,
        /// The first declaration that generates `generated`.
        first: Declaration,
        /// The later declaration that generates `generated`.
        second: Declaration,
        /// The shared generated Rust identifier.
        generated: String,
    },
    #[error("failed to encode schema for embedding: {0}")]
    SchemaSerialization(#[source] std::io::Error),
}

/// The kind of a schema declaration whose name becomes a Rust identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclarationKind {
    Model,
    Namespace,
    Record,
    Entity,
    Event,
    Field,
}

/// A named schema declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub kind: DeclarationKind,
    pub name: Identifier,
}

impl std::fmt::Display for Declaration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = match self.kind {
            DeclarationKind::Model => "model",
            DeclarationKind::Namespace => "namespace",
            DeclarationKind::Record => "record",
            DeclarationKind::Entity => "entity",
            DeclarationKind::Event => "event",
            DeclarationKind::Field => "field",
        };
        write!(f, "{kind} `{}`", self.name)
    }
}

/// A set of schema names whose generated Rust identifiers must be unique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameScope {
    /// The model, entity, and record type names in a namespace.
    Types { namespace: Vec<Identifier> },
    /// The child namespace module names in a namespace.
    Modules { namespace: Vec<Identifier> },
    /// The variants of a namespace's combined event enum.
    CombinedEventVariants { namespace: Vec<Identifier> },
    /// Event names of an entity.
    Events { entity: Path },
    /// Field names of an entity's event.
    EventFields { entity: Path, event: Identifier },
    /// Field names of a record.
    RecordFields { record: Path },
}

impl std::fmt::Display for NameScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fn namespace(f: &mut std::fmt::Formatter<'_>, path: &[Identifier]) -> std::fmt::Result {
            if path.is_empty() {
                return f.write_str("the root namespace");
            }
            f.write_str("namespace `")?;
            for (index, segment) in path.iter().enumerate() {
                if index > 0 {
                    f.write_str("::")?;
                }
                write!(f, "{segment}")?;
            }
            f.write_str("`")
        }
        match self {
            Self::Types { namespace: path } => {
                f.write_str("types in ")?;
                namespace(f, path)
            }
            Self::Modules { namespace: path } => {
                f.write_str("child namespaces of ")?;
                namespace(f, path)
            }
            Self::CombinedEventVariants { namespace: path } => {
                f.write_str("combined event variants of ")?;
                namespace(f, path)
            }
            Self::Events { entity } => write!(f, "events of entity `{entity}`"),
            Self::EventFields { entity, event } => {
                write!(f, "fields of event `{event}` on entity `{entity}`")
            }
            Self::RecordFields { record } => write!(f, "fields of record `{record}`"),
        }
    }
}

/// Generated declarations for one schema namespace.
pub struct NamespaceCode {
    /// Records, per-entity event enums, and entity markers.
    pub declarations: TokenStream,
    /// Combined events and model metadata.
    pub model: TokenStream,
}

/// Runtime paths supplied by a calling code generator.
pub struct Runtime {
    /// Module exporting event types, model traits, and `Schema` with binary
    /// serialization support. Enable the `schema-binary` feature when using
    /// `quent_events` directly.
    pub events: syn::Path,
    /// Module exporting model source provenance.
    pub build_info: syn::Path,
    /// Trait implemented by generated entity markers.
    pub entity_marker: syn::Path,
    /// Optional Serde re-export used by derives and their crate attribute.
    pub serde: Option<syn::Path>,
}

/// Generates formatted Rust source for the entire schema.
///
/// The caller must validate the schema with [`validate_schema`] first.
fn generate_str_unvalidated(
    schema: &Schema,
    opts: &Options,
    runtime: &Runtime,
) -> Result<String, Error> {
    let namespaces = namespace::Namespace::root(schema);
    let reexports = events::reexports(runtime);
    let types = generate_tree(schema, opts, &namespaces, runtime)?;
    let file = syn::parse2::<syn::File>(quote! { #reexports #types })
        .map_err(Error::InvalidGeneratedCode)?;
    Ok(prettyplease::unparse(&file))
}

/// Generates Rust types for a schema namespace and all its nested namespaces.
fn generate_tree(
    schema: &Schema,
    opts: &Options,
    namespace: &namespace::Namespace<'_>,
    runtime: &Runtime,
) -> Result<TokenStream, Error> {
    let NamespaceCode {
        declarations,
        model,
    } = generate_namespace(schema, opts, namespace, runtime)?;
    let children = namespace
        .children()
        .iter()
        .map(|child| {
            let segment = child
                .path()
                .last()
                .expect("child namespaces extend their parent");
            let module = common::module_ident(segment);
            let contents = generate_tree(schema, opts, child, runtime)?;
            Ok::<_, Error>(quote! { pub mod #module { #contents } })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(quote! { #declarations #(#children)* #model })
}
