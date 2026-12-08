// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

/// Binding a generated payload to a different entity name fails to compile.
///
/// ```compile_fail,E0080
/// mod incompatible {
///     include!(concat!(env!("OUT_DIR"), "/application_bad_name.rs"));
/// }
/// ```
#[allow(unused)]
pub mod predefined {
    include!(concat!(env!("OUT_DIR"), "/predefined.rs"));
}

/// Returns the message text for a mark event.
pub fn annotation_message(event: &predefined::AnnotationsEvent) -> Option<&str> {
    match event {
        predefined::AnnotationsEvent::Mark { message } => Some(&message.text),
        _ => None,
    }
}

impl quent_store::OrderKey for predefined::AnnotationsEvent {
    type Key = ();

    fn order_key(&self) {}
}

impl quent_store::fsm::Sequence for predefined::TaskEvent {
    fn sequence(&self) -> u16 {
        match self {
            Self::Started { seq, .. } | Self::Finished { seq } => *seq,
        }
    }
}

impl quent_store::OrderKey for predefined::TaskEvent {
    type Key = u16;

    fn order_key(&self) -> u16 {
        quent_store::fsm::Sequence::sequence(self)
    }
}
