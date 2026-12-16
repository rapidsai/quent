// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_analyzer::{
    Error,
    entity::Id,
    event::{EventIterator, EventLoader},
    ref_tree::RefTreeError,
};

#[allow(unused_imports, dead_code)]
mod model {
    include!(concat!(env!("OUT_DIR"), "/tree_model.rs"));
}

use model::{
    Branch, BranchEvent, EntityRef, Event, Leaf, LeafEvent, OtherRoot, OtherRootEvent, Root,
    RootEvent, TreeEntityId, TreeStore, Uuid, walk_tree,
    z::{Branch as ZBranch, BranchEvent as ZBranchEvent},
};

#[derive(Default)]
struct Loader {
    roots: Vec<Event<RootEvent>>,
    other_roots: Vec<Event<OtherRootEvent>>,
    branches: Vec<Event<BranchEvent>>,
    z_branches: Vec<Event<ZBranchEvent>>,
    leaves: Vec<Event<LeafEvent>>,
}

macro_rules! loader {
    ($marker:ty, $field:ident) => {
        impl EventLoader<$marker> for Loader {
            type Error = Error;
            fn events(
                &self,
            ) -> Result<
                EventIterator<<$marker as quent_analyzer::events::EntityMarker>::Payload, Error>,
                Error,
            > {
                Ok(Box::new(self.$field.clone().into_iter().map(Ok)))
            }
        }
    };
}

loader!(Root, roots);
loader!(OtherRoot, other_roots);
loader!(Branch, branches);
loader!(ZBranch, z_branches);
loader!(Leaf, leaves);

fn id(value: u128) -> Uuid {
    Uuid::from_u128(value)
}

fn loader() -> Loader {
    Loader {
        roots: [1, 10]
            .map(|value| Event::new(id(value), 0, RootEvent::Created))
            .into(),
        other_roots: vec![Event::new(id(99), 0, OtherRootEvent::Created)],
        z_branches: [(4, 1), (40, 10)]
            .map(|(child, parent)| {
                Event::new(
                    id(child),
                    0,
                    ZBranchEvent::Created {
                        parent: EntityRef::new(id(parent), ()),
                    },
                )
            })
            .into(),
        branches: [(2, 1), (20, 10)]
            .map(|(child, parent)| {
                Event::new(
                    id(child),
                    0,
                    BranchEvent::Created {
                        parent: EntityRef::new(id(parent), ()),
                    },
                )
            })
            .into(),
        leaves: [(3, 2), (30, 20)]
            .map(|(child, parent)| {
                Event::new(
                    id(child),
                    0,
                    LeafEvent::Created {
                        parent: EntityRef::new(id(parent), ()),
                    },
                )
            })
            .into(),
    }
}

#[test]
fn rejects_nil_entity_id_from_loader() {
    let loader = Loader {
        roots: vec![Event::new(Uuid::nil(), 0, RootEvent::Created)],
        ..Loader::default()
    };
    assert!(matches!(
        TreeStore::try_from_loader(&loader),
        Err(Error::NilEntityId)
    ));
}

#[test]
fn typed_root_selects_one_tree_across_entity_types() {
    let store = TreeStore::try_from_loader(&loader()).unwrap();
    let index = store.build_ref_tree_index().unwrap();
    let child = store.entity(Id::<Branch>::new(id(2))).unwrap().unwrap();
    let parent: Id<Root> = child.parent_id().unwrap();
    assert_eq!(parent.uuid(), id(1));
    assert!(store.entity(parent).unwrap().is_some());
    drop(store);
    let tree = index.ref_tree(Id::<Root>::new(id(1))).unwrap();
    assert_eq!(tree.entity_id().uuid(), id(1));
    assert_eq!(tree.child_count(), 2);
    let z_branch = tree.children::<ZBranch>().next().unwrap();
    assert_eq!(z_branch.entity_id().uuid(), id(4));
    let mut branches = tree.children::<Branch>();
    let branch = branches.next().unwrap();
    assert!(branches.next().is_none());
    assert_eq!(branch.entity_id().uuid(), id(2));
    let leaf = branch.children::<Leaf>().next().unwrap();
    assert_eq!(leaf.entity_id().uuid(), id(3));
    assert_eq!(leaf.child_count(), 0);

    let other = index.ref_tree(Id::<Root>::new(id(10))).unwrap();
    let other_branch = other.children::<Branch>().next().unwrap();
    assert_eq!(other_branch.entity_id().uuid(), id(20));
    let unrelated = index.ref_tree(Id::<OtherRoot>::new(id(99))).unwrap();
    assert_eq!(unrelated.child_count(), 0);
    let subtree = index.ref_tree(Id::<Branch>::new(id(2))).unwrap();
    let subtree_leaf = subtree.children::<Leaf>().next().unwrap();
    assert_eq!(subtree_leaf.entity_id().uuid(), id(3));
    let mut roots = index.roots().collect::<Vec<_>>();
    roots.sort();
    assert_eq!(roots, [id(1), id(10), id(99)]);
}

#[test]
fn child_without_recorded_parent_is_a_root() {
    let mut loader = loader();
    let leaf = id(50);
    loader.leaves.push(Event::new(
        leaf,
        0,
        LeafEvent::Unrelated {
            reference: EntityRef::new(id(2), ()),
        },
    ));

    let store = TreeStore::try_from_loader(&loader).unwrap();
    let index = store.build_ref_tree_index().unwrap();
    assert!(index.roots().any(|root| root == leaf));
}

#[test]
fn walks_child_types_in_schema_order_with_typed_ids() {
    let store = TreeStore::try_from_loader(&loader()).unwrap();
    let index = store.build_ref_tree_index().unwrap();
    let mut visited = Vec::new();
    walk_tree(&index, TreeEntityId::Root(Id::new(id(1))), |node, depth| {
        visited.push((node, depth));
        if matches!(node, TreeEntityId::ZBranch(_)) {
            assert_eq!(node.type_name(), "Z::Branch");
        }
        if let TreeEntityId::Branch(branch) = node {
            let entity = store.entity(branch).unwrap().unwrap();
            assert_eq!(entity.parent_id(), Some(Id::<Root>::new(id(1))));
        }
        true
    })
    .unwrap();
    assert_eq!(
        visited,
        [
            (TreeEntityId::Root(Id::new(id(1))), 0),
            (TreeEntityId::ZBranch(Id::new(id(4))), 1),
            (TreeEntityId::Branch(Id::new(id(2))), 1),
            (TreeEntityId::Leaf(Id::new(id(3))), 2),
        ]
    );

    visited.clear();
    walk_tree(
        &index,
        TreeEntityId::Branch(Id::new(id(2))),
        |node, depth| {
            visited.push((node, depth));
            true
        },
    )
    .unwrap();
    assert_eq!(
        visited,
        [
            (TreeEntityId::Branch(Id::new(id(2))), 0),
            (TreeEntityId::Leaf(Id::new(id(3))), 1),
        ]
    );
}

#[test]
fn walk_can_skip_descendants() {
    let store = TreeStore::try_from_loader(&loader()).unwrap();
    let index = store.build_ref_tree_index().unwrap();
    let mut visited = Vec::new();
    walk_tree(&index, TreeEntityId::Root(Id::new(id(1))), |node, _| {
        visited.push(node.uuid());
        !matches!(node, TreeEntityId::Branch(_))
    })
    .unwrap();
    assert_eq!(visited, [id(1), id(4), id(2)]);
}

#[test]
fn typed_lookup_rejects_absent_ids_and_ids_of_other_types() {
    let store = TreeStore::try_from_loader(&loader()).unwrap();
    let index = store.build_ref_tree_index().unwrap();
    for missing in [2, 99, 999] {
        assert!(
            matches!(index.ref_tree(Id::<Root>::new(id(missing))), Err(RefTreeError::MissingEntity(uuid)) if uuid == id(missing))
        );
    }
}

#[test]
fn index_building_rejects_uuid_collisions_across_types() {
    let mut loader = loader();
    loader
        .other_roots
        .push(Event::new(id(1), 0, OtherRootEvent::Created));
    let store = TreeStore::try_from_loader(&loader).unwrap();
    assert!(
        matches!(store.build_ref_tree_index(), Err(Error::RefTree(RefTreeError::DuplicateEntity(uuid))) if uuid == id(1))
    );
}

#[test]
fn index_building_rejects_missing_parents() {
    let mut loader = loader();
    loader.branches.push(Event::new(
        id(50),
        0,
        BranchEvent::Created {
            parent: EntityRef::new(id(999), ()),
        },
    ));
    let store = TreeStore::try_from_loader(&loader).unwrap();
    assert!(matches!(
        store.build_ref_tree_index(),
        Err(Error::RefTree(RefTreeError::MissingParent { entity, parent }))
            if entity == id(50) && parent == id(999)
    ));
}

#[test]
fn index_building_rejects_parent_ids_of_other_entity_types() {
    for wrong_parent in [2, 3, 99] {
        let mut loader = loader();
        loader.branches[0].data = BranchEvent::Created {
            parent: EntityRef::new(id(wrong_parent), ()),
        };
        let store = TreeStore::try_from_loader(&loader).unwrap();
        assert!(matches!(
            store.build_ref_tree_index(),
            Err(Error::RefTree(RefTreeError::InvalidParentType { .. }))
        ));
    }
}

#[test]
fn reference_tree_parents_follow_annotations_and_event_order() {
    use model::ParentRecord;
    use quent_analyzer::{EntityStore, entity::native::NativeStore};

    let id = Uuid::from_u128(1);
    let first = Uuid::from_u128(2);
    let later = Uuid::from_u128(3);
    let root =
        NativeStore::<Root>::try_from_events([Event::new(id, 0, RootEvent::Created)]).unwrap();
    assert_eq!(root.entity(id).unwrap().unwrap().parent_id(), None);
    let child = NativeStore::<Branch>::try_from_events([
        Event::new(
            id,
            20,
            BranchEvent::Declared {
                parent: EntityRef::new(later, ()),
            },
        ),
        Event::new(
            id,
            10,
            BranchEvent::Declared {
                parent: EntityRef::new(first, ()),
            },
        ),
    ])
    .unwrap();
    let parent: Id<Root> = child.entity(id).unwrap().unwrap().parent_id().unwrap();
    assert_eq!(parent.uuid(), first);
    for (references, expected) in [
        (None, None),
        (Some(vec![]), None),
        (
            Some(vec![EntityRef::new(first, ()), EntityRef::new(later, ())]),
            Some(first),
        ),
    ] {
        let nested = NativeStore::<Leaf>::try_from_events([
            Event::new(
                id,
                0,
                LeafEvent::Unrelated {
                    reference: EntityRef::new(later, ()),
                },
            ),
            Event::new(
                id,
                10,
                LeafEvent::Declared {
                    parent: ParentRecord { r#type: references },
                },
            ),
        ])
        .unwrap();
        assert_eq!(
            nested.entity(id).unwrap().unwrap().parent_id(),
            expected.map(Id::<Branch>::new)
        );
    }
    let missing = NativeStore::<Leaf>::try_from_events([Event::new(
        id,
        0,
        LeafEvent::Unrelated {
            reference: EntityRef::new(later, ()),
        },
    )])
    .unwrap();
    assert_eq!(missing.entity(id).unwrap().unwrap().parent_id(), None);
}
