// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_schema::test_utils::{entity, event, schema};

use crate::{GenerateError, Options, generate_str};

#[test]
fn rejects_model_store_name_conflicts() {
    let result = generate_str(
        &schema("Demo", [entity("DemoStore", [event("created", [])])], []),
        &Options::default(),
    );
    assert!(
        matches!(result, Err(GenerateError::EntityEventsNameConflict { .. })),
        "expected a name conflict, got {result:?}"
    );
}

#[test]
fn rejects_model_entity_id_name_conflicts() {
    let name = "DemoEntityId";
    let result = generate_str(
        &schema("Demo", [entity(name, [event("created", [])])], []),
        &Options::default(),
    );
    assert!(
        matches!(result, Err(GenerateError::EntityEventsNameConflict { name: conflict, .. }) if conflict == name)
    );
}

#[test]
fn rejects_extern_record_aliases_that_conflict_with_model_types() {
    use quent_schema::builder::{AnnotationsBuilder, RecordBuilder};

    let annotations = AnnotationsBuilder::new()
        .with_metadata("quent.codegen.rust.type", Some("::shared::Message".into()))
        .build()
        .unwrap();
    for name in ["DemoStore", "DemoEntityId"] {
        let record = RecordBuilder::try_new(name)
            .unwrap()
            .with_annotations(annotations.clone())
            .build()
            .unwrap();
        let model = schema("Demo", [entity("Task", [event("created", [])])], [record]);
        let result = generate_str(&model, &Options::default());
        assert!(
            matches!(result, Err(GenerateError::EntityEventsNameConflict { name: conflict, .. }) if conflict == name),
            "expected a name conflict for {name}"
        );
    }
}

#[test]
fn model_store_handles_namespaced_entities_and_field_name_collisions() {
    let source = generate_str(
        &schema(
            "Demo",
            [
                entity("Server", [event("created", [])]),
                entity("Left::Worker", [event("created", [])]),
                entity("Right::Worker", [event("created", [])]),
                entity("type", [event("created", [])]),
                entity("FooBar::Worker", [event("created", [])]),
                entity("Foo::BarWorker", [event("created", [])]),
            ],
            [],
        ),
        &Options::default(),
    )
    .unwrap();
    let file = syn::parse_file(&source).unwrap();
    let layout = file
        .items
        .iter()
        .find_map(|item| match item {
            syn::Item::Struct(item) if item.ident == "DemoStore" => Some(item),
            _ => None,
        })
        .unwrap();
    let mut fields = layout
        .fields
        .iter()
        .map(|field| field.ident.as_ref().unwrap().to_string())
        .collect::<Vec<_>>();
    fields.sort();
    assert_eq!(
        fields,
        [
            "foo_bar_worker",
            "foo_bar_worker_2",
            "left_worker",
            "r#type",
            "right_worker",
            "server"
        ]
    );
}
