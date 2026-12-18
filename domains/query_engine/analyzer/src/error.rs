// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum AnalyzerError {
    #[error("validation error: {0}")]
    Validation(String),
    #[error("invalid id: {0}")]
    InvalidId(Uuid),
    #[error("unknown entity type: {0}")]
    UnknownEntityType(String),
    #[error("this analyzer does not support the requested capability")]
    Unsupported,
    #[error("{0}")]
    External(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl AnalyzerError {
    /// Preserves the cause of an error from a store or analyzer implementation.
    pub fn from_source(error: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::External(Box::new(error))
    }
}

impl From<quent_analyzer::Error> for AnalyzerError {
    fn from(error: quent_analyzer::Error) -> Self {
        Self::from_source(error)
    }
}

impl From<quent_time::TimeError> for AnalyzerError {
    fn from(error: quent_time::TimeError) -> Self {
        Self::from_source(error)
    }
}
