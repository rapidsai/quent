// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_query_engine_analyzer::AnalyzerError;
use thiserror::Error;

#[derive(Debug, Error)]
pub(crate) enum SimulatorError {
    #[error("invalid type name: {0}")]
    InvalidTypeName(String),
    #[error("broken implementation error: {0}")]
    BrokenImpl(&'static str),
    #[error("incomplete entity: {0}")]
    IncompleteEntity(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
}

impl From<SimulatorError> for AnalyzerError {
    fn from(error: SimulatorError) -> Self {
        Self::from_source(error)
    }
}
