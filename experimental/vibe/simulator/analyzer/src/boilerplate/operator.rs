// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::{quantity, schema::operator::OperatorEvents};

use super::*;

#[derive(Clone, Copy, Debug)]
pub struct Operator<H> {
    events: H,
    active_span: Option<SpanUnixNanoSec>,
}

impl<H> Operator<H> {
    pub(crate) fn new(events: H, active_span: Option<SpanUnixNanoSec>) -> Self {
        Self {
            events,
            active_span,
        }
    }
}

impl<H> Deref for Operator<H> {
    type Target = H;

    fn deref(&self) -> &Self::Target {
        &self.events
    }
}

impl<H: OperatorEvents> OperatorEntity for Operator<H> {
    type Plan = schema::Plan;

    fn plan_id(&self) -> Option<Id<schema::Plan>> {
        self.declaration().map(|event| event.plan_id().into())
    }

    fn parent_operator_ids(&self) -> impl ExactSizeIterator<Item = Id<schema::Operator>> + '_ {
        self.declaration()
            .map(|event| event.parent_operator_ids().as_slice())
            .unwrap_or_default()
            .iter()
            .map(Id::from)
    }

    fn active_span(&self) -> Option<SpanUnixNanoSec> {
        self.active_span
    }

    fn operator_type_name(&self) -> Option<&str> {
        self.declaration().map(|event| event.type_name().as_str())
    }
}

/// Returns the operator details with activity times relative to `epoch`.
/// Statistics retain their recorded order, including repeated names.
pub(crate) fn operator_to_ui(
    operator: &Operator<impl OperatorEvents>,
    epoch: TimeUnixNanoSec,
) -> query_engine_ui::Operator {
    let declaration = operator.declaration();
    query_engine_ui::Operator {
        id: operator.id().uuid(),
        plan_id: operator.plan_id().map(|id| id.uuid()),
        parent_operator_ids: operator.parent_operator_ids().map(|id| id.uuid()).collect(),
        instance_name: declaration.map(|event| event.instance_name().clone()),
        operator_type_name: declaration.map(|event| event.type_name().clone()),
        custom_attributes: declaration
            .map(|event| event.custom_attributes().0.clone())
            .unwrap_or_default(),
        statistics: operator
            .statistics()
            .map(|event| query_engine_ui::OperatorStatistics {
                custom_statistics: event
                    .custom_attributes()
                    .iter()
                    .map(quantity::operator_statistic)
                    .collect(),
            }),
        active_span: operator
            .active_span
            .and_then(|span| span.try_to_secs_relative(epoch).ok()),
    }
}

#[cfg(test)]
mod tests {
    use quent_analyzer::{EntityStore, entity::native::NativeStore};
    use quent_dynamic_attributes::{DynamicAttribute, DynamicStruct};
    use quent_events::Event;
    use uuid::Uuid;

    use super::*;

    #[test]
    fn ui_projection_preserves_producer_order_and_repeated_names() {
        let fields = vec![
            DynamicAttribute::u64("z", 3),
            DynamicAttribute::structure(
                "Work",
                DynamicStruct(vec![
                    DynamicAttribute::u64("second", 2),
                    DynamicAttribute::u64("first", 1),
                ]),
            ),
            DynamicAttribute::u64("z", 4),
        ];
        let events = NativeStore::<schema::Operator>::try_from_events([Event::new_now(
            Uuid::from_u128(1),
            schema::OperatorEvent::Statistics {
                custom_attributes: fields.clone().into(),
            },
        )])
        .unwrap();
        let operator = Operator::new(events.entity(Uuid::from_u128(1)).unwrap().unwrap(), None);
        let ui = operator_to_ui(&operator, TimeUnixNanoSec::default());
        let statistics = ui.statistics.unwrap().custom_statistics;
        assert_eq!(
            statistics
                .iter()
                .map(|s| s.value.key.as_str())
                .collect::<Vec<_>>(),
            vec!["z", "Work", "z"]
        );
        assert_eq!(
            statistics
                .iter()
                .map(|s| s.value.clone())
                .collect::<Vec<_>>(),
            fields
        );
    }
}
