// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_instrumentation::build_info::ArtifactInfo;
use quent_instrumentation_build_example::run_with_ndjson;

#[test]
fn context_exports_the_instrumentation_schema() {
    let output = tempfile::tempdir().unwrap();
    let id = run_with_ndjson(output.path()).unwrap();
    let info = ArtifactInfo::read_sidecar(&output.path().join(id.to_string())).unwrap();
    let model = quent_yaml::parse_from_str(include_str!("../model.yaml"), None).unwrap();
    let mut expected = Vec::new();
    quent_schema::serialization::write(&model.schema, &mut expected).unwrap();
    assert_eq!(info.model.schema.as_bytes(), expected);
}
