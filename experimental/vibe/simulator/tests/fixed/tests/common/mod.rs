// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_events::Event;
use quent_instrumentation::{ExporterOptions, FileSystemExporterOptions, FileSystemFormat};
use quent_query_engine_analyzer::ui::UiAnalyzer;
use quent_simulator_analyzer::SimulatorUiAnalyzer;
use quent_simulator_fixed as fixed;
use quent_simulator_instrumentation as instrumentation;
use quent_simulator_store::{Simulator, SimulatorEvent};
use quent_store::event::{CombinedEventLoader, filesystem::Loader};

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

/// Emits the fixed scenario and builds an analyzer from its stored events.
pub fn fixed_analyzer() -> SimulatorUiAnalyzer {
    let (output, context_id) = export();
    let events = Loader::<Simulator>::try_new(
        output.path(),
        quent_store::context::ContextSet::one(context_id),
    )
    .unwrap()
    .combined_events()
    .unwrap()
    .collect::<Result<Vec<Event<SimulatorEvent>>, _>>()
    .unwrap();
    SimulatorUiAnalyzer::try_new(fixed::ENGINE, events.into_iter()).unwrap()
}
