// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use rustc_hash::FxHashMap as HashMap;

use crate::{AnalyzerError, AnalyzerResult};
use quent_analyzer::EntityHandle;
use quent_query_engine_ui as ui;
use uuid::Uuid;

use crate::PlanEntity;

/// A tree of [`PlanEntity`] values.
///
/// Plans under a `Query` may form a tree, typically with a trunk and
/// potentially a single branching point when they are fanned out over workers
/// for distributed `Engine`s.
///
/// Under the `Query` there must be always one top-level plan (the root of
/// the tree). For example, this could be what in some `Engine`s is called a
/// "logical" plan.
///
/// An `Engine` may "lower" a plan to produce a derived plan, any
/// arbitrary number of times. At some point, at least one `Worker` will
/// execute a plan, but the model is flexible enough to allow a `Worker`
/// to locally "lower" the plan further.
#[derive(Clone, Debug)]
pub struct PlanTree {
    /// The plan ID.
    pub id: Uuid,
    /// The ID of the `Worker` this plan is local to.
    pub worker: Option<Uuid>,
    /// The child plans. If this is an empty list, this is a leaf plan.
    pub children: Vec<PlanTree>,
}

impl PlanTree {
    fn build<P>(current_plan_id: Uuid, plans: &HashMap<Uuid, P>) -> AnalyzerResult<PlanTree>
    where
        P: PlanEntity,
    {
        let plan = plans
            .get(&current_plan_id)
            .ok_or(AnalyzerError::InvalidId(current_plan_id))?;

        let children = plans
            .iter()
            .filter(|(_, plan)| plan.parent_plan_id() == Some(current_plan_id))
            .map(|(&id, _)| Self::build(id, plans))
            .collect::<AnalyzerResult<Vec<_>>>()?;

        if children.is_empty() && plan.worker_id().is_none() {
            return Err(AnalyzerError::Validation(format!(
                "leaf plan {current_plan_id} must have a worker_id"
            )));
        }

        Ok(PlanTree {
            id: current_plan_id,
            worker: plan.worker_id(),
            children,
        })
    }

    pub fn try_new<P>(plans: impl Iterator<Item = P>, query_id: Uuid) -> AnalyzerResult<Self>
    where
        P: PlanEntity + EntityHandle,
    {
        let plans: HashMap<Uuid, P> = plans.map(|p| (p.id().uuid(), p)).collect();

        let root_plans: Vec<_> = plans
            .values()
            .filter(|plan| plan.parent_query_id() == Some(query_id))
            .collect();

        if root_plans.is_empty() {
            return Err(AnalyzerError::Validation(format!(
                "no root plan found for query {query_id}"
            )));
        }

        if root_plans.len() > 1 {
            return Err(AnalyzerError::Validation(format!(
                "query {} has {} root plans (expected 1): {:?}",
                query_id,
                root_plans.len(),
                root_plans.iter().map(|p| p.id().uuid()).collect::<Vec<_>>()
            )));
        }

        Self::build(root_plans[0].id().uuid(), &plans)
    }

    pub fn to_ui(&self) -> ui::PlanTree {
        ui::PlanTree {
            id: self.id,
            worker: self.worker,
            children: self.children.iter().map(|c| c.to_ui()).collect(),
        }
    }

    /// Return an iterator over [`PlanTree`] nodes in depth-first pre-order.
    pub fn iter(&self) -> PlanTreeIter<'_> {
        PlanTreeIter { stack: vec![self] }
    }
}

pub struct PlanTreeIter<'a> {
    stack: Vec<&'a PlanTree>,
}

impl<'a> Iterator for PlanTreeIter<'a> {
    type Item = &'a PlanTree;
    fn next(&mut self) -> Option<Self::Item> {
        let node = self.stack.pop()?;
        self.stack.extend(node.children.iter().rev());
        Some(node)
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use quent_analyzer::{
        entity::Id,
        events::{EntityMarker, EventPayload},
    };

    use super::*;
    use crate::PlanEntity;

    struct TestPlan {
        id: Uuid,
        parent_query_id: Option<Uuid>,
        parent_plan_id: Option<Uuid>,
        worker_id: Option<Uuid>,
    }

    struct PlanMarker;

    impl EntityMarker for PlanMarker {
        type Payload = PlanPayload;
    }

    struct PlanPayload;

    impl EventPayload for PlanPayload {
        const NAME: &'static str = "plan";
    }

    impl EntityHandle for TestPlan {
        type Entity = PlanMarker;

        fn id(&self) -> Id<PlanMarker> {
            Id::new(self.id)
        }

        fn earliest_timestamp(&self) -> quent_time::TimeUnixNanoSec {
            0
        }

        fn latest_timestamp(&self) -> quent_time::TimeUnixNanoSec {
            0
        }

        fn num_events(&self) -> NonZeroUsize {
            NonZeroUsize::MIN
        }
    }

    impl PlanEntity for &TestPlan {
        fn parent_query_id(&self) -> Option<Uuid> {
            self.parent_query_id
        }

        fn parent_plan_id(&self) -> Option<Uuid> {
            self.parent_plan_id
        }

        fn worker_id(&self) -> Option<Uuid> {
            self.worker_id
        }

        fn edges(&self) -> impl Iterator<Item = (Uuid, Uuid)> + '_ {
            std::iter::empty()
        }

        fn to_ui(&self) -> ui::Plan {
            ui::Plan {
                id: self.id,
                instance_name: None,
                parent: self.parent_plan_id.or(self.parent_query_id),
                worker_id: self.worker_id,
                edges: Vec::new(),
            }
        }
    }

    fn make_plan(
        id: Uuid,
        parent_query_id: Option<Uuid>,
        parent_plan_id: Option<Uuid>,
        worker_id: Option<Uuid>,
    ) -> TestPlan {
        TestPlan {
            id,
            parent_query_id,
            parent_plan_id,
            worker_id,
        }
    }

    // Create a tree with a tunk of two plans, then split out into 3
    // worker-local plans
    #[test]
    fn try_new() {
        let query_id = Uuid::now_v7();
        let trunk_ids = [Uuid::now_v7(), Uuid::now_v7()];
        let leaf_ids = [Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7()];
        let worker_ids = [Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7()];

        let mut plans = HashMap::default();

        plans.insert(
            trunk_ids[0],
            make_plan(trunk_ids[0], Some(query_id), None, None),
        );
        plans.insert(
            trunk_ids[1],
            make_plan(trunk_ids[1], None, Some(trunk_ids[0]), None),
        );

        for i in 0..3 {
            plans.insert(
                leaf_ids[i],
                make_plan(leaf_ids[i], None, Some(trunk_ids[1]), Some(worker_ids[i])),
            );
        }

        let tree = PlanTree::try_new(plans.values(), query_id).unwrap();

        assert_eq!(tree.id, trunk_ids[0]);
        assert_eq!(tree.children.len(), 1);
        assert_eq!(tree.children[0].id, trunk_ids[1]);
        assert_eq!(tree.children[0].children.len(), 3);

        let tree_leaf_ids: Vec<Uuid> = tree.children[0].children.iter().map(|c| c.id).collect();
        for leaf_id in &leaf_ids {
            assert!(tree_leaf_ids.contains(leaf_id));
        }

        for leaf in &tree.children[0].children {
            assert!(leaf.worker.is_some());
            assert_eq!(leaf.children.len(), 0);
        }
    }

    // Leaf plans must have a worker id.
    #[test]
    fn try_new_leaf_no_worker() {
        let query_id = Uuid::now_v7();
        let plan_id = Uuid::now_v7();

        let mut plans = HashMap::default();
        plans.insert(plan_id, make_plan(plan_id, Some(query_id), None, None));

        let result = PlanTree::try_new(plans.values(), query_id);

        assert!(matches!(result, Err(AnalyzerError::Validation(_))));
    }
}
