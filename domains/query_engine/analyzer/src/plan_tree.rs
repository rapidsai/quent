// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::{fmt::Debug, hash::Hash};

use quent_query_engine_ui as ui;
use rustc_hash::FxHashMap as HashMap;
use uuid::Uuid;

use crate::{AnalyzerError, AnalyzerResult, Plan, PlanParent};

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
pub struct PlanTree<PlanId, WorkerId> {
    /// The plan ID.
    pub id: PlanId,
    /// The ID of the `Worker` this plan is local to.
    pub worker: Option<WorkerId>,
    /// The child plans. If this is an empty list, this is a leaf plan.
    pub children: Vec<Self>,
}

impl<PlanId, WorkerId> PlanTree<PlanId, WorkerId> {
    fn attach_children(&mut self, children: &mut HashMap<PlanId, Vec<Self>>) -> AnalyzerResult<()>
    where
        PlanId: Eq + Hash + Debug,
    {
        self.children = children.remove(&self.id).unwrap_or_default();
        if self.children.is_empty() && self.worker.is_none() {
            return Err(AnalyzerError::Validation(format!(
                "leaf plan {:?} must have a worker_id",
                self.id
            )));
        }
        for child in &mut self.children {
            child.attach_children(children)?;
        }
        Ok(())
    }

    /// Builds the hierarchy rooted at the plan that belongs directly to the query.
    pub fn try_new<QueryId>(
        plans: impl Iterator<Item = Plan<PlanId, QueryId, WorkerId>>,
        query_id: QueryId,
    ) -> AnalyzerResult<Self>
    where
        QueryId: PartialEq + Debug,
        PlanId: Eq + Hash + Debug,
    {
        let mut root_plans = Vec::new();
        let mut children = HashMap::<_, Vec<Self>>::default();
        for plan in plans {
            let node = Self {
                id: plan.id,
                worker: plan.worker_id,
                children: Vec::new(),
            };
            match plan.parent {
                PlanParent::Query(id) if id == query_id => root_plans.push(node),
                PlanParent::Query(_) => continue,
                PlanParent::Plan(id) => children.entry(id).or_default().push(node),
            }
        }

        if root_plans.is_empty() {
            return Err(AnalyzerError::Validation(format!(
                "no root plan found for query {query_id:?}"
            )));
        }

        if root_plans.len() > 1 {
            return Err(AnalyzerError::Validation(format!(
                "query {query_id:?} has {} root plans (expected 1): {:?}",
                root_plans.len(),
                root_plans.iter().map(|p| &p.id).collect::<Vec<_>>()
            )));
        }

        let mut root = root_plans.remove(0);
        root.attach_children(&mut children)?;
        Ok(root)
    }

    /// Converts the tree for the UI using a distinct UUID for each plan and worker.
    pub fn to_ui(
        &self,
        plan_uuid: impl Fn(&PlanId) -> Uuid + Copy,
        worker_uuid: impl Fn(&WorkerId) -> Uuid + Copy,
    ) -> ui::PlanTree {
        ui::PlanTree {
            id: plan_uuid(&self.id),
            worker: self.worker.as_ref().map(worker_uuid),
            children: self
                .children
                .iter()
                .map(|c| c.to_ui(plan_uuid, worker_uuid))
                .collect(),
        }
    }

    /// Return an iterator over [`PlanTree`] nodes in depth-first pre-order.
    pub fn iter(&self) -> PlanTreeIter<'_, PlanId, WorkerId> {
        PlanTreeIter { stack: vec![self] }
    }
}

pub struct PlanTreeIter<'a, PlanId, WorkerId> {
    stack: Vec<&'a PlanTree<PlanId, WorkerId>>,
}

impl<'a, PlanId, WorkerId> Iterator for PlanTreeIter<'a, PlanId, WorkerId> {
    type Item = &'a PlanTree<PlanId, WorkerId>;
    fn next(&mut self) -> Option<Self::Item> {
        let node = self.stack.pop()?;
        self.stack.extend(node.children.iter().rev());
        Some(node)
    }
}

#[cfg(test)]
mod tests {
    use quent_analyzer::entity::Id;

    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct Marker<const ROLE: char>;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum PlanId {
        Logical(Id<Marker<'L'>>),
        Physical(Id<Marker<'P'>>),
    }

    type TestPlan = Plan<PlanId, Id<Marker<'Q'>>, Id<Marker<'W'>>>;

    /// Logical and physical plans with the same UUID remain distinct in the tree.
    #[test]
    fn try_new() {
        let query_id = Id::new(Uuid::now_v7());
        let uuid = Uuid::now_v7();
        let root = PlanId::Logical(uuid.into());
        let derived = PlanId::Physical(uuid.into());
        let leaf_ids = [(); 3].map(|_| PlanId::Physical(Id::new(Uuid::now_v7())));
        let mut plans = vec![
            TestPlan {
                id: root,
                parent: PlanParent::Query(query_id),
                worker_id: None,
            },
            TestPlan {
                id: derived,
                parent: PlanParent::Plan(root),
                worker_id: None,
            },
        ];
        plans.extend(leaf_ids.map(|id| TestPlan {
            id,
            parent: PlanParent::Plan(derived),
            worker_id: Some(Uuid::now_v7().into()),
        }));

        let tree = PlanTree::try_new(plans.into_iter(), query_id).unwrap();

        assert_eq!(tree.id, root);
        assert_eq!(tree.children.len(), 1);
        assert_eq!(tree.children[0].id, derived);
        assert_eq!(tree.children[0].children.len(), 3);

        let tree_leaf_ids: Vec<PlanId> = tree.children[0].children.iter().map(|c| c.id).collect();
        for leaf_id in &leaf_ids {
            assert!(tree_leaf_ids.contains(leaf_id));
        }

        for leaf in &tree.children[0].children {
            assert!(leaf.worker.is_some());
            assert!(leaf.children.is_empty());
        }

        let logical_uuid = Uuid::now_v7();
        let ui = tree.to_ui(
            |plan| match plan {
                PlanId::Logical(_) => logical_uuid,
                PlanId::Physical(id) => id.uuid(),
            },
            Id::uuid,
        );
        assert_eq!(ui.id, logical_uuid);
        assert_eq!(ui.children[0].id, uuid);
    }

    // Leaf plans must have a worker id.
    #[test]
    fn try_new_leaf_no_worker() {
        let query_id = Id::new(Uuid::now_v7());
        let leaf = TestPlan {
            id: PlanId::Logical(Id::new(Uuid::now_v7())),
            parent: PlanParent::Query(query_id),
            worker_id: None,
        };
        let result = PlanTree::try_new([leaf].into_iter(), query_id);

        assert!(matches!(result, Err(AnalyzerError::Validation(_))));
    }
}
