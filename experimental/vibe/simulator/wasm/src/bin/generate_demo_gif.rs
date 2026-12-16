// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generates the README demo GIF's deterministic browser bundle.

use std::path::PathBuf;

use quent_browser_bundle::Capabilities;
use quent_browser_bundle_build::{BuildOptions, GenerationSummary, generate_bundle};
use quent_instrumentation::{ExporterOptions, FileSystemExporterOptions, FileSystemFormat};
use quent_simulator_analyzer::schema::{Simulator, SimulatorEvent};
use quent_simulator_instrumentation as instrumentation;
use quent_simulator_showcase::{CONTEXT_ID, emit};
use quent_simulator_wasm::{MODEL_NAME, SCHEMA_DIGEST};

type SimulatorContext = instrumentation::Context<instrumentation::Simulator>;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let output = PathBuf::from(args.next().ok_or("usage: generate-demo-gif <output>")?);
    if args.next().is_some() {
        return Err("usage: generate-demo-gif <output>".into());
    }

    let summary = generate(&output)?;
    println!(
        "wrote {} events for engine {} to {}",
        summary.event_count,
        summary.engine_id,
        output.display()
    );
    Ok(())
}

fn generate(output: &std::path::Path) -> Result<GenerationSummary, Box<dyn std::error::Error>> {
    let event_dir = tempfile::tempdir()?;
    let context = SimulatorContext::try_with_id(
        CONTEXT_ID,
        ExporterOptions::FileSystem(FileSystemExporterOptions::new(
            FileSystemFormat::Ndjson,
            event_dir.path().to_path_buf(),
        )),
    )?;
    emit(&context);
    drop(context);
    let summary = generate_bundle::<Simulator>(
        event_dir.path(),
        output,
        &BuildOptions {
            model_name: MODEL_NAME,
            schema_digest: SCHEMA_DIGEST,
            analyzer_revision: env!("CARGO_PKG_VERSION"),
            capabilities: Capabilities {
                data_flow: true,
                nvtx: false,
            },
        },
        |event| matches!(event.data, SimulatorEvent::Engine(_)).then_some(event.id),
    )?;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_identical_bundles() {
        let output = tempfile::tempdir().unwrap();
        let first = output.path().join("first.quent-browser");
        let second = output.path().join("second.quent-browser");

        generate(&first).unwrap();
        generate(&second).unwrap();

        assert_eq!(
            std::fs::read(first).unwrap(),
            std::fs::read(second).unwrap()
        );
    }
}
