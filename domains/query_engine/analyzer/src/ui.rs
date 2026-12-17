// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::collections::HashMap;
use std::path::Path;

use crate::{AnalyzerError, AnalyzerResult};
use quent_events::Event;
use quent_io_types::ImporterResult;
use quent_query_engine_ui as ui;
use quent_ui::{
    entities::request::EntityListRequest,
    timeline::{
        categorical::CategoricalTimelineRequest,
        request::{BulkChunkedTimelineRequest, BulkTimelineRequest, SingleTimelineRequest},
        response::{
            BulkChunkedTimelinesResponse, BulkTimelinesResponse, BulkTimelinesResponseEntry,
            SingleTimelineResponse,
        },
    },
};
use uuid::Uuid;

use crate::{QueryEngineModel, plan_tree::PlanTree};

/// Provides the analyses and data representations required by the Quent UI for
/// query engines.
///
/// Implementers combine information from the [`QueryEngineModel`] with
/// application-specific information to produce query summaries, query
/// bundles, resource timelines and other data for visualization.
///
/// Quent has no semantic module for query engines yet. Each analyzer
/// therefore maps its schema to the UI types by hand, for example by
/// selecting which fields describe an operator and its statistics.
// TODO(johanpel): Use the query engine semantic module to generate these
// conversions. See https://github.com/rapidsai/quent/issues/288.
pub trait UiAnalyzer {
    type Event;
    type Model: QueryEngineModel;

    /// Builds an analyzer from the recorded events for one engine.
    fn try_new(
        engine_id: Uuid,
        events: impl Iterator<Item = Event<Self::Event>>,
    ) -> AnalyzerResult<Self>
    where
        Self: Sized;

    /// Extract engine metadata from an event stream without fully building the model.
    ///
    /// Iterates events until the engine init event is found, then returns a
    /// partial [`Engine`](ui::Engine) (without `duration_s`).
    ///
    /// The common case is for this event to be on of the first events ever
    /// flushed, so it will typically be found early.
    // TODO(johanpel): still this function should be used with care. We need
    // some form of an engine index.
    fn extract_engine(
        engine_id: Uuid,
        events: impl Iterator<Item = Event<Self::Event>>,
    ) -> AnalyzerResult<ui::Engine>
    where
        Self: Sized;

    /// Top-level UI attribute key used to group the initial engine catalog.
    /// Nested attribute paths are not supported.
    fn engine_initial_group_by_attribute() -> Option<String>
    where
        Self: Sized,
    {
        None
    }

    /// Top-level UI attribute key used to group the initial query catalog.
    /// Nested attribute paths are not supported.
    fn query_initial_group_by_attribute(&self) -> Option<String> {
        None
    }

    /// Returns the engine metadata for display, including the duration if known.
    fn engine(&self) -> AnalyzerResult<ui::Engine>;

    /// Returns a summary of each recorded query for the engine's query list.
    fn queries(&self) -> AnalyzerResult<Vec<ui::Query>>;

    /// Deliver a UI-friendly `QueryBundle` with all high-level yet
    /// non-volumous information related to this query.
    fn query_bundle(&self, query_id: Uuid) -> AnalyzerResult<ui::QueryBundle>;

    /// Borrows the domain model with the engine's own plan, operator and port IDs.
    fn query_engine_model(&self) -> &Self::Model;

    /// Return a resource timeline for a single resource (or resource group).
    fn single_resource_timeline(
        &self,
        request: SingleTimelineRequest<ui::QueryFilter, ui::OperatorFilter>,
    ) -> AnalyzerResult<SingleTimelineResponse>;

    /// List the entities matching a scope, window, and filter, ranked by the
    /// requested sort key and sliced to the requested page.
    fn list_entities(
        &self,
        request: EntityListRequest<ui::QueryFilter, ui::OperatorFilter>,
    ) -> AnalyzerResult<ui::EntityListResponse>;

    /// Return a set of resource timelines in bulk.
    fn bulk_resource_timeline(
        &self,
        request: BulkTimelineRequest<ui::QueryFilter, ui::OperatorFilter>,
    ) -> AnalyzerResult<BulkTimelinesResponse>;

    /// Return chunked bulk timelines: multiple time windows per entry.
    ///
    /// The default implementation falls back to one `bulk_resource_timeline`
    /// call per config — correct, but pays the per-call setup cost N times.
    /// Implementors should override this to amortize expensive per-call work
    /// (e.g. iterating every task in the model) across all configs in a
    /// single pass.
    fn bulk_chunked_resource_timeline(
        &self,
        request: BulkChunkedTimelineRequest<ui::QueryFilter, ui::OperatorFilter>,
    ) -> AnalyzerResult<BulkChunkedTimelinesResponse> {
        let mut entries: HashMap<String, Vec<BulkTimelinesResponseEntry>> = request
            .entries
            .keys()
            .map(|k| (k.clone(), Vec::with_capacity(request.configs.len())))
            .collect();

        for config in &request.configs {
            let inner_entries = request
                .entries
                .iter()
                .map(|(k, e)| (k.clone(), e.clone().with_config(*config)))
                .collect();
            let mut response = self.bulk_resource_timeline(BulkTimelineRequest {
                entries: inner_entries,
                app_params: request.app_params.clone(),
            })?;
            for (k, slot) in entries.iter_mut() {
                let entry = response.entries.remove(k.as_str()).unwrap_or_else(|| {
                    BulkTimelinesResponseEntry::Error {
                        message: format!("missing entry '{k}' in chunked fallback"),
                    }
                });
                slot.push(entry);
            }
        }

        Ok(BulkChunkedTimelinesResponse { entries })
    }

    /// Return, for every operator of a query, a binned categorical timeline
    /// over (entity state, analyzer-defined dimension), for one or more
    /// analyzer-declared measures. Powers the UI's data-flow-over-time view of
    /// the query plan.
    ///
    /// The default implementation returns [`AnalyzerError::Unsupported`]
    /// (served as HTTP 501), so existing analyzers keep compiling and the UI
    /// hides the view.
    fn data_flow_timeline(
        &self,
        _request: CategoricalTimelineRequest<ui::QueryFilter>,
    ) -> AnalyzerResult<ui::DataFlowTimelineBinned> {
        Err(AnalyzerError::Unsupported)
    }
}

/// Boxed owned stream of an analyzer's [`UiAnalyzer::Event`] from
/// [`QuentViewer::import_events`].
pub type ViewerEventStream<A> = Box<dyn Iterator<Item = Event<<A as UiAnalyzer>::Event>>>;

/// Model viewer entry point for `quent-open`: connects the event importer to
/// the rendering [`UiAnalyzer`].
///
/// `quent-open` builds a viewer knowing only the analyzer's *crate name*: it
/// names `<crate>::Viewer` in the generated wrapper and reaches the analyzer
/// through the associated [`Analyzer`](Self::Analyzer) type. So the model
/// records only its analyzer package — never the analyzer's concrete type path,
/// which the model couldn't name anyway (the marker's instrumentation crate does
/// not depend on the analyzer crate).
///
/// Implement it on a local unit type named `Viewer` at the analyzer crate root
/// (the path `quent-open` requires). The associated [`Analyzer`](Self::Analyzer)
/// and the model's `import_events` share an event type, so the wiring is checked
/// at compile time.
pub trait QuentViewer {
    /// The analyzer that renders this model's events.
    type Analyzer: UiAnalyzer + Send + Sync + 'static;

    /// Returns lightweight entity associations used to index one runtime context.
    ///
    /// This must avoid full event import and analyzer construction because it is called while
    /// discovering every available context.
    fn context_inventory(dir: &Path) -> ImporterResult<quent_analyzer::context::ContextInventory>;

    /// Reconstruct the model's event stream from one context directory, yielding
    /// events of the [`Analyzer`](Self::Analyzer)'s event type. Wraps the model
    /// marker's generated `import_events`.
    fn import_events(dir: &Path) -> ImporterResult<ViewerEventStream<Self::Analyzer>>;
}

/// Converts a plan hierarchy for the UI using a distinct UUID for each plan and worker.
pub fn plan_tree_to_ui<PlanId, WorkerId>(
    tree: &PlanTree<PlanId, WorkerId>,
    plan_uuid: impl Fn(&PlanId) -> Uuid + Copy,
    worker_uuid: impl Fn(&WorkerId) -> Uuid + Copy,
) -> ui::PlanTree {
    ui::PlanTree {
        id: plan_uuid(&tree.id),
        worker: tree.worker.as_ref().map(worker_uuid),
        children: tree
            .children
            .iter()
            .map(|child| plan_tree_to_ui(child, plan_uuid, worker_uuid))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plan and worker IDs are mapped independently throughout the hierarchy.
    #[test]
    fn converts_plan_tree_ids() {
        let tree = PlanTree {
            id: 0,
            worker: None,
            children: vec![PlanTree {
                id: 1,
                worker: Some(0),
                children: vec![],
            }],
        };
        let plans = [Uuid::now_v7(), Uuid::now_v7()];
        let worker = Uuid::now_v7();
        let ui = plan_tree_to_ui(&tree, |id| plans[*id], |_| worker);

        assert_eq!(ui.id, plans[0]);
        assert_eq!(ui.worker, None);
        assert_eq!(ui.children[0].id, plans[1]);
        assert_eq!(ui.children[0].worker, Some(worker));
    }
}
