// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::{hint::black_box, time::Duration};

use criterion::{BatchSize, BenchmarkId, Criterion, criterion_group, criterion_main};
use quent_schema::{Annotations, DataType, Entity, Event, Field, Identifier, Path, Record, Schema};

enum Lookup<'a> {
    Entity(Path),
    Record(Path),
    Event(&'a Entity, Identifier),
    EventField(&'a Event, Identifier),
    RecordField(&'a Record, Identifier),
    Constraint(&'a Annotations, String),
    Metadata(&'a Annotations, String),
}

impl Lookup<'_> {
    fn run(&self, schema: &Schema) -> bool {
        match self {
            Self::Entity(path) => schema.entity(path).is_some(),
            Self::Record(path) => schema.record(path).is_some(),
            Self::Event(entity, name) => entity.event(name).is_some(),
            Self::EventField(event, name) => event.field(name).is_some(),
            Self::RecordField(record, name) => record.field(name).is_some(),
            Self::Constraint(annotations, name) => annotations.constraint(name).is_some(),
            Self::Metadata(annotations, name) => annotations.metadata(name).is_some(),
        }
    }
}

fn collect_annotations<'a>(annotations: &'a Annotations, lookups: &mut Vec<Lookup<'a>>) {
    for entry in annotations.constraints() {
        lookups.push(Lookup::Constraint(annotations, entry.name().to_owned()));
    }
    for entry in annotations.metadata_entries() {
        lookups.push(Lookup::Metadata(annotations, entry.name().to_owned()));
    }
}

fn collect_field_annotations<'a>(field: &'a Field, lookups: &mut Vec<Lookup<'a>>) {
    collect_annotations(field.annotations(), lookups);
    let mut ty = field.ty();
    loop {
        match ty {
            DataType::Option(inner) | DataType::List(inner) => ty = inner,
            DataType::EntityRef { annotations, data } => {
                collect_annotations(annotations, lookups);
                let Some(inner) = data else { break };
                ty = inner;
            }
            _ => break,
        }
    }
}

fn lookup_named_random(c: &mut Criterion) {
    let model = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../experimental/vibe/simulator/model.yaml");
    let schema = quent_yaml::parse_from_file(model).unwrap().schema;
    let mut lookups = Vec::new();
    collect_annotations(schema.annotations(), &mut lookups);
    for entity in schema.entities() {
        lookups.push(Lookup::Entity(entity.path().clone()));
        collect_annotations(entity.annotations(), &mut lookups);
        for event in entity.events() {
            lookups.push(Lookup::Event(entity, event.name().clone()));
            collect_annotations(event.annotations(), &mut lookups);
            for field in event.fields() {
                lookups.push(Lookup::EventField(event, field.name().clone()));
                collect_field_annotations(field, &mut lookups);
            }
        }
    }
    for record in schema.records() {
        lookups.push(Lookup::Record(record.path().clone()));
        collect_annotations(record.annotations(), &mut lookups);
        for field in record.fields() {
            lookups.push(Lookup::RecordField(record, field.name().clone()));
            collect_field_annotations(field, &mut lookups);
        }
    }
    assert!(lookups.iter().all(|lookup| lookup.run(&schema)));

    let mut rng = fastrand::Rng::with_seed(42);
    let mut group = c.benchmark_group("schema");
    group.warm_up_time(Duration::from_millis(100));
    group.measurement_time(Duration::from_secs(1));
    group.sample_size(20);
    group.sampling_mode(criterion::SamplingMode::Flat);
    let workload = format!("named_random_{}", lookups.len());
    group.bench_function(BenchmarkId::new("lookup", workload), |b| {
        b.iter_batched_ref(
            || {
                let mut order: Vec<_> = lookups.iter().collect();
                rng.shuffle(&mut order);
                order
            },
            |order| {
                for lookup in order.iter() {
                    black_box(lookup.run(&schema));
                }
            },
            BatchSize::LargeInput,
        );
    });
}

criterion_group!(benches, lookup_named_random);
criterion_main!(benches);
