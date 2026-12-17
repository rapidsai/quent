// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema::port::PortEvents;

use super::*;

pub type Port<'a> = QueryEngineEntity<&'a NativeEntity<schema::Port>>;

impl<H: PortEvents> PortEntity for QueryEngineEntity<H> {
    type Operator = schema::Operator;

    fn operator_id(&self) -> Option<Id<schema::Operator>> {
        self.declaration().map(|event| event.operator_id().into())
    }
}

/// Returns the port details for the UI, including any recorded statistics.
pub(crate) fn port_to_ui(port: &QueryEngineEntity<impl PortEvents>) -> query_engine_ui::Port {
    query_engine_ui::Port {
        id: port.id().uuid(),
        operator_id: port.operator_id().map(|id| id.uuid()),
        instance_name: port
            .declaration()
            .map(|event| event.instance_name().clone()),
        statistics: port
            .statistics()
            .map(|event| query_engine_ui::PortStatistics {
                custom_statistics: event.custom_attributes().0.clone(),
            }),
    }
}
