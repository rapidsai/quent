// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_analyzer::event::{CombinedEventLoader, filesystem::Loader};
use quent_events::Event;
use quent_instrumentation::{ExporterOptions, FileSystemExporterOptions, FileSystemFormat};
use quent_query_engine_analyzer::ui::UiAnalyzer;
use quent_simulator_analyzer::SimulatorUiAnalyzer;
use quent_simulator_analyzer::schema::{Simulator, SimulatorEvent};
use quent_simulator_fixed as fixed;
use quent_simulator_instrumentation as instrumentation;

type SimulatorContext = instrumentation::Context<instrumentation::Simulator>;

// The indexed simulator has one slot. Only emission needs exclusive access.
pub fn export() -> (tempfile::TempDir, uuid::Uuid) {
    static EMISSION: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = EMISSION.lock().unwrap();
    let output = tempfile::tempdir().unwrap();
    let ctx = SimulatorContext::try_new(ExporterOptions::FileSystem(
        FileSystemExporterOptions::new(FileSystemFormat::Ndjson, output.path().to_path_buf()),
    ))
    .unwrap();
    let context_id = ctx.id();
    fixed::emit(&ctx);
    drop(ctx);
    (output, context_id)
}

pub fn fixed_events() -> Vec<Event<SimulatorEvent>> {
    let (output, context_id) = export();
    Loader::<Simulator>::try_new(
        output.path(),
        quent_analyzer::context::ContextSet::one(context_id),
    )
    .unwrap()
    .combined_events()
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

pub fn fixed_analyzer() -> SimulatorUiAnalyzer {
    SimulatorUiAnalyzer::try_new(fixed::ENGINE, fixed_events().into_iter()).unwrap()
}
