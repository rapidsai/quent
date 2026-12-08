// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::collections::HashSet;

use quent_schema::{
    DataType, Path, Record, Schema,
    visitor::{Cursor, Element, Visitor},
};

/// Reports every internal reference that does not resolve.
///
/// Note that constraints adding internal references to schema elements through
/// annotations are responsible for validating those internal references
/// themselves.
pub(crate) struct UnresolvedReferences<'a> {
    schema: &'a Schema,
    record_paths: Option<HashSet<&'a Path>>,
    found: Vec<String>,
}

impl<'a> UnresolvedReferences<'a> {
    pub(crate) fn new(schema: &'a Schema) -> Self {
        Self {
            schema,
            record_paths: None,
            found: Vec::new(),
        }
    }
}

impl Visitor for UnresolvedReferences<'_> {
    type Output = Vec<String>;
    fn visit(&mut self, cursor: &Cursor) {
        let Element::DataType(DataType::Record(name)) = cursor.current() else {
            return;
        };
        let paths = self
            .record_paths
            .get_or_insert_with(|| self.schema.records().map(Record::path).collect());
        if !paths.contains(name) {
            self.found.push(format!("{cursor}: {name}"));
        }
    }
    fn finish(self) -> Self::Output {
        self.found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quent_schema::test_utils::{entity, event, field, record, record_type, schema};

    fn unresolved(schema: &Schema) -> Vec<String> {
        schema.walk(UnresolvedReferences::new(schema))
    }

    #[test]
    fn consistent_schema_passes() {
        let s = schema(
            "S",
            vec![entity(
                "E",
                vec![event("Ev", vec![field("f", DataType::U64)])],
            )],
            vec![record("R", vec![field("rf", record_type("R"))])],
        );
        assert!(unresolved(&s).is_empty());
    }

    #[test]
    fn unresolved_record_reference_is_reported() {
        let s = schema(
            "S",
            vec![entity(
                "E",
                vec![event("Ev", vec![field("f", record_type("ghost"))])],
            )],
            vec![],
        );
        assert_eq!(
            unresolved(&s),
            vec!["S.E.Ev.f.Record(ghost): ghost".to_string()]
        );
    }

    #[test]
    fn resolved_record_reference_passes() {
        let s = schema(
            "S",
            vec![entity(
                "E",
                vec![event("Ev", vec![field("f", record_type("R"))])],
            )],
            vec![record("R", vec![])],
        );
        assert!(unresolved(&s).is_empty());
    }

    #[test]
    fn references_into_nested_data_types_are_checked() {
        let ty = DataType::Option(Box::new(DataType::List(Box::new(record_type("ghost")))));
        let s = schema(
            "S",
            vec![entity("E", vec![event("Ev", vec![field("f", ty)])])],
            vec![],
        );
        assert!(unresolved(&s).iter().any(|r| r.contains("ghost")));
    }

    #[test]
    fn qualified_record_reference_resolves() {
        let s = schema(
            "S",
            [entity(
                "Bar::E",
                [event("Ev", [field("f", record_type("Foo::R"))])],
            )],
            [record("Foo::R", [])],
        );

        assert!(unresolved(&s).is_empty());
    }
}
