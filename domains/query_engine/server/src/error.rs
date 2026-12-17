// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use axum::{http::StatusCode, response::IntoResponse};
use quent_analyzer::AnalyzerError;
use quent_io::ImporterError;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("query not found: {0}")]
    QueryNotFound(Uuid),
    #[error("analyzer error: {0}")]
    Analyzer(#[from] AnalyzerError),
    #[error("importer error: {0}")]
    Importer(#[from] ImporterError),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("cache error: {0}")]
    Cache(String),
    #[error("task join error: {0}")]
    Join(#[from] tokio::task::JoinError),
    #[error("time error: {0}")]
    Time(#[from] quent_time::TimeError),
}

pub type ServerResult<T> = std::result::Result<T, ServerError>;

impl ServerError {
    pub(crate) fn from_query_bundle_error(query_id: Uuid, error: AnalyzerError) -> Self {
        match error {
            AnalyzerError::InvalidId(id) if id == query_id => Self::QueryNotFound(id),
            error => error.into(),
        }
    }
}

impl From<ServerError> for StatusCode {
    fn from(value: ServerError) -> Self {
        match value {
            ServerError::QueryNotFound(_) => StatusCode::NOT_FOUND,
            // A capability the analyzer opted out of is not a server fault:
            // clients probe for optional endpoints (e.g. the data-flow view)
            // and hide the feature on 501.
            ServerError::Analyzer(quent_analyzer::AnalyzerError::Unsupported) => {
                StatusCode::NOT_IMPLEMENTED
            }
            ServerError::Importer(_)
            | ServerError::Analyzer(_)
            | ServerError::Io(_)
            | ServerError::Cache(_)
            | ServerError::Join(_)
            | ServerError::Time(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for ServerError {
    fn into_response(self) -> axum::response::Response {
        let text = self.to_string();
        let status: StatusCode = self.into();
        (status, text).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_query_bundle_returns_not_found() {
        let query_id = Uuid::from_u128(1);
        let response =
            ServerError::from_query_bundle_error(query_id, AnalyzerError::InvalidId(query_id))
                .into_response();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn query_bundle_errors_for_other_entities_remain_server_failures() {
        let query_id = Uuid::from_u128(1);
        let entity_id = Uuid::from_u128(2);
        let response =
            ServerError::from_query_bundle_error(query_id, AnalyzerError::InvalidId(entity_id))
                .into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
