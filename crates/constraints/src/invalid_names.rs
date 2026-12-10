// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::{collections::HashSet, hash::Hash};

use quent_schema::{
    Constraint, Entity, Event, Field, Metadata, Record,
    visitor::{Cursor, Element, Visitor},
};

#[derive(Default)]
pub(crate) struct InvalidNames {
    type_paths: Vec<String>,
    member_names: Vec<String>,
}

fn duplicates<T: Copy + Eq + Hash>(names: impl Iterator<Item = T>) -> impl Iterator<Item = T> {
    let mut seen = HashSet::new();
    let mut reported = HashSet::new();
    names.filter(move |name| !seen.insert(*name) && reported.insert(*name))
}

impl InvalidNames {
    fn check_annotation_names<'a>(
        &mut self,
        cursor: &Cursor,
        kind: &str,
        names: impl Iterator<Item = &'a str>,
    ) {
        let mut seen = HashSet::new();
        let mut reported = HashSet::new();
        for name in names {
            if name.is_empty() {
                self.member_names
                    .push(format!("{cursor}: {kind} name is empty"));
            } else if !seen.insert(name) && reported.insert(name) {
                self.member_names
                    .push(format!("{cursor}: duplicate {kind} `{name}`"));
            }
        }
    }
}

impl Visitor for InvalidNames {
    type Output = (Vec<String>, Vec<String>);

    fn visit(&mut self, cursor: &Cursor) {
        let mut report = |kind, name: &str| {
            self.member_names
                .push(format!("{cursor}: duplicate {kind} `{name}`"));
        };
        match cursor.current() {
            Element::Schema(schema) => {
                let paths = schema
                    .records()
                    .map(Record::path)
                    .chain(schema.entities().map(Entity::path));
                self.type_paths
                    .extend(duplicates(paths).map(ToString::to_string));
            }
            Element::Entity(entity) => {
                for name in duplicates(entity.events().map(Event::name)) {
                    report("event", name);
                }
            }
            Element::Event(event) => {
                for name in duplicates(event.fields().map(Field::name)) {
                    report("field", name);
                }
            }
            Element::Record(record) => {
                for name in duplicates(record.fields().map(Field::name)) {
                    report("field", name);
                }
            }
            Element::Annotations(annotations) => {
                self.check_annotation_names(
                    cursor,
                    "constraint",
                    annotations.constraints().map(Constraint::name),
                );
                self.check_annotation_names(
                    cursor,
                    "metadata entry",
                    annotations.metadata_entries().map(Metadata::name),
                );
            }
            Element::Field(_) | Element::DataType(_) => {}
        }
    }

    fn finish(self) -> Self::Output {
        (self.type_paths, self.member_names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quent_schema::test_utils::{entity, event, record, unchecked_schema};

    #[test]
    fn reports_a_path_used_by_both_type_kinds() {
        let schema = unchecked_schema(
            "Schema",
            [
                entity("Shared", [event("event", [])]),
                entity("Foo::Q", [event("event", [])]),
                entity("Bar::Q", [event("event", [])]),
            ],
            [
                record("Shared", []),
                record("Foo::R", []),
                record("Bar::R", []),
            ],
        );

        assert_eq!(
            schema.walk(InvalidNames::default()).0,
            ["Shared".to_string()]
        );
    }
}
