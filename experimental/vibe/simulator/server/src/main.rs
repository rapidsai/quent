// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::{net::ToSocketAddrs, path::PathBuf};

use clap::Parser;
use nvtx_server::{import_context_events, routes as nvtx_routes};
use quent_analyzer::context::index_contexts;
use quent_analyzer::event::{CombinedEventLoader, filesystem::Loader};
use quent_io::ExporterOptions;
use quent_io::filesystem::{self, Format};
use quent_mcp::{http_routes as mcp_routes, local_api_base};
use quent_query_engine_analyzer::ui::QuentViewer;
use quent_query_engine_server::{
    analyzer_service_router_with_routes, collector_service, initialize_tracing,
};
use quent_simulator_analyzer::schema::Simulator;
use quent_simulator_analyzer::{SimulatorUiAnalyzer, Viewer};
use quent_simulator_instrumentation::SimulatorCollectorSink;
use tokio::net::TcpListener;

mod defaults {
    /// Default collector socket address to listen on.
    pub(crate) const QUENT_COLLECTOR_ADDRESS: &str = "[::]:7836";
    /// Default analyzer socket address to listen on.
    pub(crate) const QUENT_ANALYZER_ADDRESS: &str = "[::]:8080";
}

mod env {
    /// Collector socket address environment variable name.
    pub(crate) const QUENT_COLLECTOR_ADDRESS: &str = "QUENT_COLLECTOR_ADDRESS";
    /// Collector output directory environment variable name.
    pub(crate) const QUENT_COLLECTOR_OUTPUT_DIR: &str = "QUENT_COLLECTOR_OUTPUT_DIR";
    /// Exporter type environment variable name.
    pub(crate) const QUENT_COLLECTOR_EXPORTER: &str = "QUENT_COLLECTOR_EXPORTER";
    /// Analyzer socket address environment variable name.
    pub(crate) const QUENT_ANALYZER_ADDRESS: &str = "QUENT_ANALYZER_ADDRESS";
    /// Optional CORS address environment variable name.
    pub(crate) const QUENT_ANALYZER_CORS_ADDRESS: &str = "QUENT_ANALYZER_CORS_ADDRESS";
}

#[derive(Parser)]
struct Args {
    /// Log level filter (e.g. "debug", "info", "warn", "error").
    /// Overridden by the RUST_LOG environment variable if set.
    #[arg(long, default_value = "info")]
    log_level: String,

    /// Socket address for the collector gRPC server (e.g. `[::]:7836`).
    /// Overridden by the QUENT_COLLECTOR_ADDRESS environment variable if set.
    #[arg(long, default_value = defaults::QUENT_COLLECTOR_ADDRESS, env = env::QUENT_COLLECTOR_ADDRESS)]
    collector_address: String,

    /// Exporter format for collected event data (ndjson, msgpack, postcard).
    /// Overridden by the QUENT_COLLECTOR_EXPORTER environment variable if set.
    #[arg(long, default_value = "ndjson", env = env::QUENT_COLLECTOR_EXPORTER)]
    exporter: String,

    /// Output directory for collected event data.
    /// Overridden by the QUENT_COLLECTOR_OUTPUT_DIR environment variable if set.
    #[arg(long, default_value = "events", env = env::QUENT_COLLECTOR_OUTPUT_DIR)]
    output_dir: PathBuf,

    /// Socket address for the analyzer HTTP server (e.g. `[::]:8080`).
    /// Overridden by the QUENT_ANALYZER_ADDRESS environment variable if set.
    #[arg(long, default_value = defaults::QUENT_ANALYZER_ADDRESS, env = env::QUENT_ANALYZER_ADDRESS)]
    analyzer_address: String,

    /// Address to allow CORS requests from (e.g. "http://localhost:5173").
    /// If not set, CORS is disabled.
    /// Overridden by the QUENT_CORS_ADDRESS environment variable if set.
    #[arg(long, env = env::QUENT_ANALYZER_CORS_ADDRESS)]
    cors_address: Option<String>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Args {
        log_level,
        cors_address,
        collector_address,
        exporter,
        output_dir,
        analyzer_address,
    } = Args::parse();

    initialize_tracing(&log_level);

    let collector_addr = collector_address
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| format!("unable to resolve socket address: {collector_address}"))?;

    let importer_output_dir = output_dir.clone();
    let lister_output_dir = output_dir.clone();
    let nvtx_output_dir = output_dir.clone();

    let format = match exporter.as_str() {
        "ndjson" => Format::Ndjson,
        "msgpack" => Format::Msgpack,
        "postcard" => Format::Postcard,
        other => return Err(format!("unknown exporter: {other}").into()),
    };
    let exporter_kind =
        ExporterOptions::FileSystem(filesystem::exporter::Options::new(format, output_dir));

    let collector = async {
        collector_service::<SimulatorCollectorSink, _>(move |id| {
            SimulatorCollectorSink::try_new(id, exporter_kind.clone()).map_err(|e| e.to_string())
        })?
        .serve(collector_addr)
        .await
        .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })
    };

    let analyzer_addr = analyzer_address
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| format!("unable to resolve socket address: {analyzer_address}"))?;
    let mcp_routes = mcp_routes(&local_api_base(analyzer_addr))?;

    // Index the exported contexts by engine instance: each engine's telemetry is
    // the engine's own context plus its workers' contexts.
    let lister = move || {
        index_contexts(&lister_output_dir, |context_dir| {
            Ok(Viewer::context_inventory(context_dir)?)
        })
    };

    // Reconstruct one context's combined event stream from its per-entity
    // subdirectories; the analyzer cache chains this across all the contexts that
    // make up an engine instance.
    let importer = move |context_id| {
        let events = Loader::<Simulator>::try_new(
            &importer_output_dir,
            quent_analyzer::context::ContextSet::one(context_id),
        )
        .map_err(quent_io::ImporterError::other)?
        .combined_events()
        .map_err(quent_io::ImporterError::other)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(quent_io::ImporterError::other)?;
        Ok::<Box<dyn Iterator<Item = _>>, quent_query_engine_server::error::ServerError>(Box::new(
            events.into_iter(),
        ))
    };

    let analyzer = async {
        axum::serve(
            TcpListener::bind(analyzer_addr).await?,
            analyzer_service_router_with_routes::<SimulatorUiAnalyzer>(
                Box::new(importer),
                Box::new(lister),
                cors_address,
                nvtx_routes(Box::new(move |context_id| {
                    import_context_events(&nvtx_output_dir, context_id)
                }))
                .merge(mcp_routes),
            )?
            .into_make_service(),
        )
        .await?;
        Ok::<(), Box<dyn std::error::Error>>(())
    };

    tracing::info!("listening on {collector_addr} and {analyzer_addr}");

    tokio::try_join!(collector, analyzer)?;

    Ok(())
}
