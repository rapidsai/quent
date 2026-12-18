// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use axum::{http::StatusCode, response::IntoResponse};
use quent_io::ImporterError;
use quent_query_engine_analyzer::AnalyzerError;
use quent_resource::analysis::MAX_TIMELINE_BINS;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("analyzer error: {0}")]
    Analyzer(#[from] AnalyzerError),
    #[error("importer error: {0}")]
    Importer(#[from] ImporterError),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("cache error: {0}")]
    Cache(String),
    #[error("requested {0} timeline bins, maximum is {MAX_TIMELINE_BINS}")]
    TooManyTimelineBins(u16),
    #[error("task join error: {0}")]
    Join(#[from] tokio::task::JoinError),
    #[error("time error: {0}")]
    Time(#[from] quent_time::TimeError),
}

pub type ServerResult<T> = std::result::Result<T, ServerError>;

impl From<ServerError> for StatusCode {
    fn from(value: ServerError) -> Self {
        match value {
            ServerError::Analyzer(AnalyzerError::UnknownEntityType(_))
            | ServerError::TooManyTimelineBins(_) => StatusCode::BAD_REQUEST,
            // A capability the analyzer opted out of is not a server fault:
            // clients probe for optional endpoints (e.g. the data-flow view)
            // and hide the feature on 501.
            ServerError::Analyzer(AnalyzerError::Unsupported) => StatusCode::NOT_IMPLEMENTED,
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
    fn unknown_entity_type_is_a_bad_request() {
        let error = ServerError::from(AnalyzerError::UnknownEntityType("Taks".into()));
        assert_eq!(error.into_response().status(), StatusCode::BAD_REQUEST);
    }
}
