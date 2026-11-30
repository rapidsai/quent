// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
    routing::{get, post},
};

use quent_query_engine_analyzer::ui::UiAnalyzer;
use quent_query_engine_ui::{self as ui, ServerContract};
use quent_ui::entities::request::EntityListRequest;
use quent_ui::timeline::{
    categorical::CategoricalTimelineRequest,
    request::{BulkTimelineRequest, SingleTimelineRequest},
    response::{BulkTimelinesResponse, SingleTimelineResponse},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{error::ServerResult, state::ServiceState};

#[cfg(feature = "ui")]
pub(crate) mod embedded {
    use axum::{
        http::{StatusCode, header},
        response::IntoResponse,
    };
    use rust_embed::Embed;

    #[derive(Embed)]
    #[folder = "../../../ui/dist/"]
    struct UiAssets;

    pub async fn serve(uri: axum::http::Uri) -> impl IntoResponse {
        let path = uri.path().trim_start_matches('/');
        let file = UiAssets::get(path).or_else(|| UiAssets::get("index.html"));
        match file {
            Some(content) => {
                let mime = mime_guess::from_path(if path.is_empty() || !path.contains('.') {
                    "index.html"
                } else {
                    path
                })
                .first_or_octet_stream();
                (
                    StatusCode::OK,
                    [(header::CONTENT_TYPE, mime.as_ref().to_string())],
                    content.data.into_owned(),
                )
                    .into_response()
            }
            None => StatusCode::NOT_FOUND.into_response(),
        }
    }
}

#[derive(Deserialize)]
struct ListEnginesQuery {
    #[serde(default)]
    with_metadata: bool,
}

// TODO(johanpel): pagination
/// List all available engines.
#[cfg_attr(feature = "swagger", utoipa::path(
    get,
    path = "/api/engines",
    tag = "engines",
    responses(
        (status = 200, description = "Engine catalog, optionally with metadata via ?with_metadata=true", body = Object)
    )
))]
#[tracing::instrument(skip_all, err)]
async fn list_engines<A>(
    State(state): State<ServiceState<A>>,
    Query(query): Query<ListEnginesQuery>,
) -> ServerResult<Json<ui::EngineListResponse>>
where
    A: UiAnalyzer + Send + Sync + 'static,
{
    Ok(Json(state.list_engines(query.with_metadata).await?))
}

/// Get details for a specific engine.
#[cfg_attr(feature = "swagger", utoipa::path(
    get,
    path = "/api/engines/{engine_id}",
    tag = "engines",
    params(
        ("engine_id" = Uuid, Path, description = "The engine ID")
    ),
    responses(
        (status = 200, description = "Engine details", body = Object)
    )
))]
#[tracing::instrument(skip_all, err)]
async fn engine<A>(
    State(state): State<ServiceState<A>>,
    Path(engine_id): Path<Uuid>,
) -> ServerResult<Json<ui::Engine>>
where
    A: UiAnalyzer + Send + Sync + 'static,
{
    Ok(Json(state.engine(engine_id).await?))
}

/// List every Quent context attributed to an engine.
#[cfg_attr(feature = "swagger", utoipa::path(
    get,
    path = "/api/engines/{engine_id}/contexts",
    tag = "engines",
    params(
        ("engine_id" = Uuid, Path, description = "The engine ID")
    ),
    responses(
        (status = 200, description = "Contexts contributing telemetry to the engine", body = Object)
    )
))]
#[tracing::instrument(skip_all, err)]
async fn engine_contexts<A>(
    State(state): State<ServiceState<A>>,
    Path(engine_id): Path<Uuid>,
) -> ServerResult<Json<ui::EngineContexts>>
where
    A: UiAnalyzer + Send + Sync + 'static,
{
    Ok(Json(state.engine_contexts(engine_id).await?))
}

// TODO(johanpel): pagination
/// List all queries for an engine.
#[cfg_attr(feature = "swagger", utoipa::path(
    get,
    path = "/api/engines/{engine_id}/queries",
    tag = "engines",
    params(
        ("engine_id" = Uuid, Path, description = "The engine ID")
    ),
    responses(
        (status = 200, description = "List of queries in the engine", body = Object)
    )
))]
#[tracing::instrument(skip_all, err)]
async fn list_queries<A>(
    State(state): State<ServiceState<A>>,
    Path(engine_id): Path<Uuid>,
) -> ServerResult<Json<ui::QueryListResponse>>
where
    A: UiAnalyzer + Send + Sync + 'static,
{
    Ok(Json(state.queries(engine_id).await?))
}

/// Fetch the query plan for a given query.
#[cfg_attr(feature = "swagger", utoipa::path(
    get,
    path = "/api/engines/{engine_id}/query/{query_id}",
    tag = "engines",
    params(
        ("engine_id" = Uuid, Path, description = "The engine ID"),
        ("query_id" = Uuid, Path, description = "The query ID")
    ),
    responses(
        (status = 200, description = "Query bundle with entities, plan tree, and resource tree", body = Object)
    )
))]
#[tracing::instrument(skip_all, err)]
async fn query<A>(
    State(state): State<ServiceState<A>>,
    Path((engine_id, query_id)): Path<(Uuid, Uuid)>,
) -> ServerResult<Json<ui::QueryBundle>>
where
    A: UiAnalyzer + Send + Sync + 'static,
{
    Ok(Json(state.query(engine_id, query_id).await?))
}

/// Stream operator facts as Arrow IPC for the Perspective pivot table.
#[cfg_attr(feature = "swagger", utoipa::path(
    get,
    path = "/api/engines/{engine_id}/query/{query_id}/operators.arrow",
    tag = "engines",
    params(
        ("engine_id" = Uuid, Path, description = "The engine ID"),
        ("query_id" = Uuid, Path, description = "The query ID")
    ),
    responses(
        (status = 200, description = "Operator facts encoded as an Arrow IPC stream", content_type = "application/vnd.apache.arrow.stream")
    )
))]
#[tracing::instrument(skip_all, err)]
async fn operator_table<A>(
    State(state): State<ServiceState<A>>,
    Path((engine_id, query_id)): Path<(Uuid, Uuid)>,
) -> ServerResult<Response>
where
    A: UiAnalyzer + Send + Sync + 'static,
{
    let bytes = state.operator_table_arrow(engine_id, query_id).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/vnd.apache.arrow.stream"),
            (header::CACHE_CONTROL, "private, no-cache"),
        ],
        bytes,
    )
        .into_response())
}

/// Fetch a single resource or resource-group timeline.
#[cfg_attr(feature = "swagger", utoipa::path(
    post,
    path = "/api/engines/{engine_id}/timeline/single",
    tag = "timelines",
    params(
        ("engine_id" = Uuid, Path, description = "The engine ID")
    ),
    request_body = Object,
    responses(
        (status = 200, description = "Single resource timeline with binned data", body = Object)
    )
))]
#[tracing::instrument(skip_all, err)]
async fn single_timeline<A>(
    State(state): State<ServiceState<A>>,
    Path(engine_id): Path<Uuid>,
    Json(request): Json<SingleTimelineRequest<ui::QueryFilter, ui::OperatorFilter>>,
) -> ServerResult<Json<SingleTimelineResponse>>
where
    A: UiAnalyzer + Send + Sync + 'static,
{
    Ok(Json(state.single_timeline(engine_id, request).await?))
}

/// Fetch multiple resource/resource-group timelines in one request.
#[cfg_attr(feature = "swagger", utoipa::path(
    post,
    path = "/api/engines/{engine_id}/timeline/bulk",
    tag = "timelines",
    params(
        ("engine_id" = Uuid, Path, description = "The engine ID")
    ),
    request_body = Object,
    responses(
        (status = 200, description = "Bulk resource timelines", body = Object)
    )
))]
#[tracing::instrument(skip_all, err)]
async fn bulk_timelines<A>(
    State(state): State<ServiceState<A>>,
    Path(engine_id): Path<Uuid>,
    Json(request): Json<BulkTimelineRequest<ui::QueryFilter, ui::OperatorFilter>>,
) -> ServerResult<Json<BulkTimelinesResponse>>
where
    A: UiAnalyzer + Send + Sync + 'static,
{
    Ok(Json(state.bulk_timelines(engine_id, request).await?))
}

/// Fetch the per-operator data-flow distribution timeline for a query.
///
/// Not cached in v1; the response shape is `combine_chunks`-compatible
/// (`BinnedSpanSec` config with `Vec<f64>` leaves), so chunked caching à la
/// `timeline_cache` can be added later without a protocol change.
#[cfg_attr(feature = "swagger", utoipa::path(
    post,
    path = "/api/engines/{engine_id}/timeline/data-flow",
    tag = "timelines",
    params(
        ("engine_id" = Uuid, Path, description = "The engine ID")
    ),
    request_body = Object,
    responses(
        (status = 200, description = "Per-operator categorical data-flow timeline; 501 when the analyzer does not support it", body = Object)
    )
))]
#[tracing::instrument(skip_all, err)]
async fn data_flow_timeline<A>(
    State(state): State<ServiceState<A>>,
    Path(engine_id): Path<Uuid>,
    Json(request): Json<CategoricalTimelineRequest<ui::QueryFilter>>,
) -> ServerResult<Json<ui::DataFlowTimelineBinned>>
where
    A: UiAnalyzer + Send + Sync + 'static,
{
    Ok(Json(state.data_flow_timeline(engine_id, request).await?))
}

/// List the entities of a resource or resource group, ranked and paged.
#[cfg_attr(feature = "swagger", utoipa::path(
    post,
    path = "/api/engines/{engine_id}/entities",
    tag = "entities",
    params(
        ("engine_id" = Uuid, Path, description = "The engine ID")
    ),
    request_body = Object,
    responses(
        (status = 200, description = "Ranked, paged list of entities", body = Object)
    )
))]
#[tracing::instrument(skip_all, err)]
async fn entities<A>(
    State(state): State<ServiceState<A>>,
    Path(engine_id): Path<Uuid>,
    Json(request): Json<EntityListRequest<ui::QueryFilter, ui::OperatorFilter>>,
) -> ServerResult<Json<ui::EntityListResponse>>
where
    A: UiAnalyzer + Send + Sync + 'static,
{
    Ok(Json(state.entities(engine_id, request).await?))
}

#[cfg(feature = "swagger")]
#[derive(utoipa::OpenApi)]
#[openapi(
    paths(
        list_engines,
        engine,
        engine_contexts,
        list_queries,
        query,
        operator_table,
        single_timeline,
        bulk_timelines,
        data_flow_timeline,
        entities,
    ),
    tags(
        (name = "engines", description = "Engine and query management"),
        (name = "timelines", description = "Resource timeline data"),
        (name = "entities", description = "Entity list queries"),
    )
)]
pub(crate) struct ApiDoc;

pub fn routes<A>(state: ServiceState<A>) -> Router<()>
where
    A: UiAnalyzer + Send + Sync + 'static,
{
    Router::new()
        .route("/", get(list_engines))
        .route("/{engine_id}", get(engine))
        .route("/{engine_id}/contexts", get(engine_contexts))
        .route("/{engine_id}/queries", get(list_queries))
        .route("/{engine_id}/query/{query_id}", get(query))
        .route(
            "/{engine_id}/query/{query_id}/operators.arrow",
            get(operator_table),
        )
        .route("/{engine_id}/timeline/single", post(single_timeline))
        .route("/{engine_id}/timeline/bulk", post(bulk_timelines))
        .route("/{engine_id}/timeline/data-flow", post(data_flow_timeline))
        .route("/{engine_id}/entities", post(entities))
        .with_state(state)
}
