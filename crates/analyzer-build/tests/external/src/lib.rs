// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_analyzer::Timestamped;

#[allow(unused)]
pub mod predefined {
    include!(concat!(env!("OUT_DIR"), "/predefined.rs"));
}

/// Returns mark messages in the supplied event order.
pub fn annotation_messages(events: &[Timestamped<predefined::AnnotationsEvent>]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| match &event.data {
            predefined::AnnotationsEvent::Mark { message } => Some(message.text.as_str()),
            _ => None,
        })
        .collect()
}
