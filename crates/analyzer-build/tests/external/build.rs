// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::path::Path;

use quent_analyzer_build::{EventOptions, Options, generate};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let options = Options {
        events: EventOptions::default(),
        filesystem: false,
        ..Options::default()
    };

    println!("cargo:rerun-if-changed=predefined.yaml");
    let predefined = quent_yaml::parse_from_file(root.join("predefined.yaml"))?;
    generate(&predefined.schema, &options)?;

    println!("cargo:rerun-if-changed=application.yaml");
    let application = quent_yaml::parse_from_file(root.join("application.yaml"))?;
    generate(&application.schema, &options)?;
    Ok(())
}
