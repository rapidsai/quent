// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::schema::plan::PlanEvents;

use super::*;

pub type Plan<'a> = QueryEngineEntity<&'a NativeEntity<schema::Plan>>;

impl<H: PlanEvents> PlanEntity for QueryEngineEntity<H> {
    type Query = schema::Query;
    type Worker = schema::Worker;
    type Port = schema::Port;

    fn parent_query_id(&self) -> Option<Id<schema::Query>> {
        let parent = self.declaration().parent();
        parent
            .plan_id
            .is_none()
            .then_some(Id::from(&parent.query_id))
    }

    fn parent_plan_id(&self) -> Option<Id<schema::Plan>> {
        self.declaration().parent().plan_id.as_ref().map(Id::from)
    }

    fn worker_id(&self) -> Option<Id<schema::Worker>> {
        self.declaration().worker_id().as_ref().map(Id::from)
    }

    fn edges(&self) -> impl Iterator<Item = (Id<schema::Port>, Id<schema::Port>)> + '_ {
        self.declaration()
            .edges()
            .iter()
            .map(|edge| (Id::from(&edge.source), Id::from(&edge.target)))
    }
}

/// Returns the plan for the UI with its parent plan ID, or its query ID
/// for a root plan.
pub(crate) fn plan_to_ui(plan: &QueryEngineEntity<impl PlanEvents>) -> query_engine_ui::Plan {
    query_engine_ui::Plan {
        id: plan.id().uuid(),
        instance_name: Some(plan.declaration().instance_name().clone()),
        parent: plan
            .parent_plan_id()
            .map(|id| id.uuid())
            .or_else(|| plan.parent_query_id().map(|id| id.uuid())),
        worker_id: plan.worker_id().map(|id| id.uuid()),
        edges: plan
            .edges()
            .map(|(source, target)| query_engine_ui::Edge {
                source: source.uuid(),
                target: target.uuid(),
            })
            .collect(),
    }
}
