// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema::plan::PlanEvents;

use super::*;

pub(crate) fn plan(
    events: &impl PlanEvents,
) -> domain::Plan<Id<schema::Plan>, Id<schema::Query>, Id<schema::Worker>> {
    let declaration = events.declaration();
    let parent = declaration.parent();
    domain::Plan {
        id: events.id(),
        parent: match &parent.plan_id {
            Some(id) => domain::PlanParent::Plan(id.into()),
            None => domain::PlanParent::Query(Id::from(&parent.query_id)),
        },
        worker_id: declaration.worker_id().as_ref().map(Id::from),
    }
}

pub(crate) fn plan_edges(
    events: &impl PlanEvents,
) -> impl Iterator<Item = domain::Edge<Id<schema::Port>>> {
    events
        .declaration()
        .edges()
        .iter()
        .map(|edge| domain::Edge {
            source: Id::from(&edge.source),
            target: Id::from(&edge.target),
        })
}

/// Returns the plan for the UI with its parent plan ID, or its query ID
/// for a root plan.
pub(crate) fn plan_to_ui(events: &impl PlanEvents) -> query_engine_ui::Plan {
    let plan = plan(events);
    query_engine_ui::Plan {
        id: plan.id.uuid(),
        instance_name: Some(events.declaration().instance_name().clone()),
        parent: Some(match plan.parent {
            domain::PlanParent::Query(id) => id.uuid(),
            domain::PlanParent::Plan(id) => id.uuid(),
        }),
        worker_id: plan.worker_id.map(|id| id.uuid()),
        edges: plan_edges(events)
            .map(|edge| query_engine_ui::Edge {
                source: edge.source.uuid(),
                target: edge.target.uuid(),
            })
            .collect(),
    }
}
