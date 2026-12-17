// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::hash::Hash;

use quent_analyzer::entity::Id;
use quent_events::EntityMarker;
use quent_query_engine_ui as ui;
use rustc_hash::FxHashMap as HashMap;

use crate::{AnalyzerError, AnalyzerResult, PlanEntity};

/// A tree of plans and their assigned workers.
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
pub struct PlanTree<P: EntityMarker, W: EntityMarker> {
    /// The plan ID.
    pub id: Id<P>,
    /// The ID of the `Worker` this plan is local to.
    pub worker: Option<Id<W>>,
    /// The child plans. If this is an empty list, this is a leaf plan.
    pub children: Vec<Self>,
}

impl<P: EntityMarker, W: EntityMarker> PlanTree<P, W> {
    fn build<H>(plan: &H, plans: &HashMap<Id<P>, H>) -> AnalyzerResult<Self>
    where
        H: PlanEntity<Entity = P, Worker = W>,
        P: PartialEq,
    {
        let id = plan.id();
        let children = plans
            .values()
            .filter(|child| child.parent_plan_id().as_ref() == Some(&id))
            .map(|child| Self::build(child, plans))
            .collect::<AnalyzerResult<Vec<_>>>()?;

        let worker = plan.worker_id();
        if children.is_empty() && worker.is_none() {
            return Err(AnalyzerError::Validation(format!(
                "leaf plan {} must have a worker_id",
                id.uuid()
            )));
        }

        Ok(Self {
            id,
            worker,
            children,
        })
    }

    /// Builds the hierarchy rooted at the plan that belongs directly to the query.
    pub fn try_new<H>(
        plans: impl Iterator<Item = H>,
        query_id: Id<H::Query>,
    ) -> AnalyzerResult<Self>
    where
        H: PlanEntity<Entity = P, Worker = W>,
        H::Query: PartialEq,
        P: Eq + Hash,
    {
        let plans: HashMap<_, _> = plans.map(|plan| (plan.id(), plan)).collect();
        let root_plans: Vec<_> = plans
            .values()
            .filter(|plan| plan.parent_query_id().as_ref() == Some(&query_id))
            .collect();

        if root_plans.is_empty() {
            return Err(AnalyzerError::Validation(format!(
                "no root plan found for query {}",
                query_id.uuid()
            )));
        }

        if root_plans.len() > 1 {
            return Err(AnalyzerError::Validation(format!(
                "query {} has {} root plans (expected 1): {:?}",
                query_id.uuid(),
                root_plans.len(),
                root_plans.iter().map(|p| p.id().uuid()).collect::<Vec<_>>()
            )));
        }

        Self::build(root_plans[0], &plans)
    }

    pub fn to_ui(&self) -> ui::PlanTree {
        ui::PlanTree {
            id: self.id.uuid(),
            worker: self.worker.as_ref().map(Id::uuid),
            children: self.children.iter().map(|c| c.to_ui()).collect(),
        }
    }

    /// Return an iterator over [`PlanTree`] nodes in depth-first pre-order.
    pub fn iter(&self) -> PlanTreeIter<'_, P, W> {
        PlanTreeIter { stack: vec![self] }
    }
}

pub struct PlanTreeIter<'a, P: EntityMarker, W: EntityMarker> {
    stack: Vec<&'a PlanTree<P, W>>,
}

impl<'a, P: EntityMarker, W: EntityMarker> Iterator for PlanTreeIter<'a, P, W> {
    type Item = &'a PlanTree<P, W>;
    fn next(&mut self) -> Option<Self::Item> {
        let node = self.stack.pop()?;
        self.stack.extend(node.children.iter().rev());
        Some(node)
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use quent_analyzer::EntityHandle;
    use quent_events::EventPayload;
    use uuid::Uuid;

    use super::*;
    use crate::PlanEntity;

    struct TestPlan {
        id: Uuid,
        parent_query_id: Option<Uuid>,
        parent_plan_id: Option<Uuid>,
        worker_id: Option<Uuid>,
    }

    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    struct Marker<const ROLE: char>;

    type Plan = Marker<'P'>;

    impl<const ROLE: char> EntityMarker for Marker<ROLE> {
        type Payload = PlanPayload;
    }

    struct PlanPayload;

    impl EventPayload for PlanPayload {
        const NAME: &'static str = "plan";
    }

    impl EntityHandle for TestPlan {
        type Entity = Plan;

        fn id(&self) -> Id<Plan> {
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
        type Query = Marker<'Q'>;
        type Worker = Marker<'W'>;
        type Port = Marker<'E'>;

        fn parent_query_id(&self) -> Option<Id<Self::Query>> {
            self.parent_query_id.map(Id::new)
        }

        fn parent_plan_id(&self) -> Option<Id<Plan>> {
            self.parent_plan_id.map(Id::new)
        }

        fn worker_id(&self) -> Option<Id<Self::Worker>> {
            self.worker_id.map(Id::new)
        }

        fn edges(&self) -> impl Iterator<Item = (Id<Self::Port>, Id<Self::Port>)> + '_ {
            std::iter::empty()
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

        let tree = PlanTree::try_new(plans.values(), query_id.into()).unwrap();

        assert_eq!(tree.id.uuid(), trunk_ids[0]);
        assert_eq!(tree.children.len(), 1);
        assert_eq!(tree.children[0].id.uuid(), trunk_ids[1]);
        assert_eq!(tree.children[0].children.len(), 3);

        let tree_leaf_ids: Vec<Uuid> = tree.children[0]
            .children
            .iter()
            .map(|c| c.id.uuid())
            .collect();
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

        let result = PlanTree::try_new(plans.values(), query_id.into());

        assert!(matches!(result, Err(AnalyzerError::Validation(_))));
    }
}
