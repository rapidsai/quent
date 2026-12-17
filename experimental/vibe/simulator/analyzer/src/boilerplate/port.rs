// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema::port::PortEvents;

use super::*;

pub(crate) fn port(
    events: &impl PortEvents,
) -> domain::Port<Id<schema::Port>, Id<schema::Operator>> {
    domain::Port {
        id: events.id(),
        operator_id: events.declaration().map(|event| event.operator_id().into()),
    }
}

/// Returns the port details for the UI, including any recorded statistics.
pub(crate) fn port_to_ui(events: &impl PortEvents) -> query_engine_ui::Port {
    let port = port(events);
    query_engine_ui::Port {
        id: port.id.uuid(),
        operator_id: port.operator_id.map(|id| id.uuid()),
        instance_name: events
            .declaration()
            .map(|event| event.instance_name().clone()),
        statistics: events
            .statistics()
            .map(|event| query_engine_ui::PortStatistics {
                custom_statistics: event.custom_attributes().0.clone(),
            }),
    }
}
