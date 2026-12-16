// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::collections::BTreeSet;

use crate::error::SimulatorError;

use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};

use crate::schema::{
    self, SimulatorEntityId, SimulatorStore, gpu::GpuEvents, gpu_memory::GpuMemoryEvents,
    host_memory::HostMemoryEvents, network::NetworkEvents, network_channel::NetworkChannelEvents,
    pcie_channel::PcieChannelEvents, storage::StorageEvents, storage_channel::StorageChannelEvents,
    task_executor::TaskExecutorEvents, task_executor_thread::TaskExecutorThreadEvents,
};
use quent_analyzer::ref_tree::RefTreeIndex;
use quent_analyzer::{
    EntityHandle,
    entity::{EntityStore, Id, native::NativeEntity},
};
use quent_query_engine_analyzer::QueryEngineModel;
use quent_query_engine_analyzer::{AnalyzerError, AnalyzerResult};
use quent_query_engine_ui::EntityRef;
use quent_time::span::SpanUnixNanoSec;
use quent_ui::{
    entities::request::EntityScope,
    fsm::FsmTypeSelection,
    resource::{ResourceGroupNode, ResourceGroupTypeDecl, ResourceTree},
};
use uuid::Uuid;

pub use crate::boilerplate::{Engine, Operator, Plan, Port, Query, Worker};

use crate::{
    boilerplate::{Task, validate_fsm},
    view::SimulatorModelQueryView,
};

const RESOURCE_TYPE_DISPLAY_ORDER: [&str; 7] = [
    "task_executor_thread",
    "host_memory",
    "gpu_memory",
    "network_channel",
    "pcie_channel",
    "storage_channel",
    "storage",
];

fn resource_type_name(entity: SimulatorEntityId) -> Option<&'static str> {
    Some(match entity {
        SimulatorEntityId::HostMemory(_) => "host_memory",
        SimulatorEntityId::Storage(_) => "storage",
        SimulatorEntityId::GpuMemory(_) => "gpu_memory",
        SimulatorEntityId::TaskExecutorThread(_) => "task_executor_thread",
        SimulatorEntityId::StorageChannel(_) => "storage_channel",
        SimulatorEntityId::PcieChannel(_) => "pcie_channel",
        SimulatorEntityId::NetworkChannel(_) => "network_channel",
        _ => return None,
    })
}

fn derive_resource_scope_types(
    model: &SimulatorModel,
) -> AnalyzerResult<HashMap<String, ResourceGroupTypeDecl>> {
    let mut declarations = HashMap::<_, (Vec<FsmTypeSelection>, BTreeSet<String>)>::default();
    for (resource_id, resource_name) in model.resources() {
        let resource_type = model.resource_type(resource_name)?;
        let mut parent = model.parent_id(resource_id);
        while let Some(parent_id) = parent {
            let (entity, next_parent) = model.tree_entities[&parent_id];
            parent = next_parent;
            if resource_type_name(entity).is_some() {
                continue;
            }

            let (used_by, contains) = declarations.entry(entity.type_name()).or_default();
            if contains.insert(resource_name.to_owned()) {
                for &entity_type in &resource_type.used_by {
                    let entity_type = FsmTypeSelection::Type(entity_type.to_owned());
                    if !used_by.contains(&entity_type) {
                        used_by.push(entity_type);
                    }
                }
            }
        }
    }

    Ok(declarations
        .into_iter()
        .map(|(name, (used_by_entity_types, contains_resource_types))| {
            let mut resource_type_order: Vec<_> = contains_resource_types.into_iter().collect();
            resource_type_order.sort_by_key(|name| {
                RESOURCE_TYPE_DISPLAY_ORDER
                    .iter()
                    .position(|&resource_type| resource_type == name)
                    .unwrap_or(usize::MAX)
            });
            let declaration = ResourceGroupTypeDecl {
                name: name.to_owned(),
                display_order: std::iter::once(FsmTypeSelection::All)
                    .chain(used_by_entity_types)
                    .collect(),
                contains_resource_types: resource_type_order,
            };
            (name.to_owned(), declaration)
        })
        .collect())
}

fn ui_entity_ref(entity: SimulatorEntityId) -> EntityRef {
    let uuid = entity.uuid();
    match entity {
        SimulatorEntityId::Engine(_) => EntityRef::Engine(uuid),
        SimulatorEntityId::Worker(_) => EntityRef::Worker(uuid),
        SimulatorEntityId::Query(_) => EntityRef::Query(uuid),
        SimulatorEntityId::Plan(_) => EntityRef::Plan(uuid),
        SimulatorEntityId::Operator(_) => EntityRef::Operator(uuid),
        SimulatorEntityId::Port(_) => EntityRef::Port(uuid),
        SimulatorEntityId::TaskExecutor(_)
        | SimulatorEntityId::Network(_)
        | SimulatorEntityId::Gpu(_) => EntityRef::ResourceGroup(uuid),
        SimulatorEntityId::Task(_) => EntityRef::Application {
            type_name: Task::TYPE_NAME.to_owned(),
            id: uuid,
        },
        SimulatorEntityId::HostMemory(_)
        | SimulatorEntityId::Storage(_)
        | SimulatorEntityId::GpuMemory(_)
        | SimulatorEntityId::TaskExecutorThread(_)
        | SimulatorEntityId::StorageChannel(_)
        | SimulatorEntityId::PcieChannel(_)
        | SimulatorEntityId::NetworkChannel(_) => EntityRef::Resource(uuid),
    }
}

pub(crate) struct ResourceType {
    pub(crate) name: &'static str,
    pub(crate) capacities: &'static [quent_analyzer::resource::CapacityDecl],
    used_by: Vec<&'static str>,
}

impl ResourceType {
    fn new<E: quent_analyzer::resource::ResourceMarker>(name: &'static str) -> Self {
        Self {
            name,
            capacities: E::CAPACITIES,
            used_by: Vec::new(),
        }
    }

    pub(crate) fn used_by(&self) -> &[&'static str] {
        &self.used_by
    }
}

pub(crate) type QueryView<'a> = Query<&'a NativeEntity<schema::Query>>;
pub(crate) type OperatorView<'a> = Operator<&'a NativeEntity<schema::Operator>>;

/// A model of the simulator engine.
pub struct SimulatorModel {
    engine_id: Uuid,
    pub(crate) store: SimulatorStore,
    ref_tree: RefTreeIndex,
    tree_entities: HashMap<Uuid, (SimulatorEntityId, Option<Uuid>)>,
    operator_spans: HashMap<Uuid, SpanUnixNanoSec>,
    pub(crate) resource_types: HashMap<&'static str, ResourceType>,
    pub(crate) resource_group_types: HashMap<String, ResourceGroupTypeDecl>,
}

macro_rules! entity_store {
    ($marker:ident, $handle:ty, |$model:ident, $entity:ident| $view:expr) => {
        impl EntityStore<schema::$marker> for SimulatorModel {
            type Error = AnalyzerError;
            type Handle<'a> = $handle;

            fn entity_ids(&self) -> AnalyzerResult<impl Iterator<Item = Id<schema::$marker>>> {
                Ok(self.store.entity_ids::<schema::$marker>()?)
            }

            fn entities(&self) -> AnalyzerResult<impl Iterator<Item = Self::Handle<'_>>> {
                let $model = self;
                Ok(self
                    .store
                    .entities::<schema::$marker>()?
                    .map(move |$entity| $view))
            }

            fn entity(
                &self,
                id: impl Into<Id<schema::$marker>>,
            ) -> AnalyzerResult<Option<Self::Handle<'_>>> {
                let $model = self;
                Ok(self
                    .store
                    .entity::<schema::$marker>(id)?
                    .map(|$entity| $view))
            }
        }
    };
}

entity_store!(Engine, Engine<'a>, |_model, entity| Engine::from(entity));
entity_store!(Query, QueryView<'a>, |_model, entity| Query::from(entity));
entity_store!(Worker, Worker<'a>, |_model, entity| Worker::from(entity));
entity_store!(Plan, Plan<'a>, |_model, entity| Plan::from(entity));
entity_store!(Operator, OperatorView<'a>, |model, entity| Operator::new(
    entity,
    model.operator_spans.get(&entity.id().uuid()).copied(),
));
entity_store!(Port, Port<'a>, |_model, entity| Port::from(entity));

impl<'store> QueryEngineModel<'store> for SimulatorModel {
    type EngineMarker = schema::Engine;
    type QueryMarker = schema::Query;
    type WorkerMarker = schema::Worker;
    type PlanMarker = schema::Plan;
    type OperatorMarker = schema::Operator;
    type PortMarker = schema::Port;

    fn engine(&'store self) -> AnalyzerResult<Engine<'store>> {
        self.lookup::<schema::Engine>(self.engine_id)
    }
}

impl SimulatorModel {
    pub(crate) fn tasks(&self) -> AnalyzerResult<impl Iterator<Item = Task<'_>>> {
        Ok(self.store.entities::<schema::Task>()?.map(Task::new))
    }

    pub(crate) fn task(&self, id: Uuid) -> AnalyzerResult<Option<Task<'_>>> {
        Ok(self.store.entity::<schema::Task>(id)?.map(Task::new))
    }

    pub(crate) fn query_view(&self, query_id: Uuid) -> AnalyzerResult<SimulatorModelQueryView<'_>> {
        SimulatorModelQueryView::try_new(self, query_id)
    }

    pub(crate) fn resource_instance_name(&self, resource_id: Uuid) -> Option<&str> {
        self.store
            .entity::<schema::HostMemory>(resource_id)
            .ok()
            .flatten()
            .map(|entity| entity.declaration().instance_name().as_str())
            .or_else(|| {
                self.store
                    .entity::<schema::Storage>(resource_id)
                    .ok()
                    .flatten()
                    .map(|entity| entity.declaration().instance_name().as_str())
            })
            .or_else(|| {
                self.store
                    .entity::<schema::GpuMemory>(resource_id)
                    .ok()
                    .flatten()
                    .map(|entity| entity.declaration().instance_name().as_str())
            })
            .or_else(|| {
                self.store
                    .entity::<schema::TaskExecutorThread>(resource_id)
                    .ok()
                    .flatten()
                    .map(|entity| entity.declaration().instance_name().as_str())
            })
            .or_else(|| {
                self.store
                    .entity::<schema::StorageChannel>(resource_id)
                    .ok()
                    .flatten()
                    .map(|entity| entity.declaration().instance_name().as_str())
            })
            .or_else(|| {
                self.store
                    .entity::<schema::PcieChannel>(resource_id)
                    .ok()
                    .flatten()
                    .map(|entity| entity.declaration().instance_name().as_str())
            })
            .or_else(|| {
                self.store
                    .entity::<schema::NetworkChannel>(resource_id)
                    .ok()
                    .flatten()
                    .map(|entity| entity.declaration().instance_name().as_str())
            })
    }

    pub(crate) fn resource_scope_instance_name(&self, entity_id: Uuid) -> Option<&str> {
        self.store
            .entity::<schema::TaskExecutor>(entity_id)
            .ok()
            .flatten()
            .map(|entity| entity.declaration().instance_name().as_str())
            .or_else(|| {
                self.store
                    .entity::<schema::Network>(entity_id)
                    .ok()
                    .flatten()
                    .map(|entity| entity.declaration().instance_name().as_str())
            })
            .or_else(|| {
                self.store
                    .entity::<schema::Gpu>(entity_id)
                    .ok()
                    .flatten()
                    .map(|entity| entity.declaration().instance_name().as_str())
            })
    }
}

impl SimulatorModel {
    pub(crate) fn resource_type_of(&self, id: Uuid) -> AnalyzerResult<&ResourceType> {
        self.tree_entities
            .get(&id)
            .and_then(|(entity, _)| {
                resource_type_name(*entity).and_then(|name| self.resource_types.get(name))
            })
            .ok_or(AnalyzerError::InvalidId(id))
    }

    pub(crate) fn resource_type(&self, name: &str) -> AnalyzerResult<&ResourceType> {
        self.resource_types
            .get(name)
            .ok_or_else(|| SimulatorError::InvalidTypeName(name.to_owned()).into())
    }

    pub(crate) fn parent_id(&self, id: Uuid) -> Option<Uuid> {
        self.tree_entities.get(&id).and_then(|(_, parent)| *parent)
    }

    pub(crate) fn resources(&self) -> impl Iterator<Item = (Uuid, &'static str)> + '_ {
        self.tree_entities
            .iter()
            .filter_map(|(&id, (entity, _))| resource_type_name(*entity).map(|name| (id, name)))
    }

    pub(crate) fn resource_groups(&self) -> impl Iterator<Item = (Uuid, &'static str)> + '_ {
        self.tree_entities
            .iter()
            .filter_map(|(&id, (entity, _))| match entity {
                SimulatorEntityId::TaskExecutor(_)
                | SimulatorEntityId::Network(_)
                | SimulatorEntityId::Gpu(_) => Some((id, entity.type_name())),
                _ => None,
            })
    }

    pub(crate) fn resource_ids_of_type(
        &self,
        root: Uuid,
        name: &str,
        visible: Option<&HashSet<Uuid>>,
    ) -> AnalyzerResult<HashSet<Uuid>> {
        if !self.tree_entities.contains_key(&root)
            || visible.is_some_and(|ids| !ids.contains(&root))
        {
            return Err(AnalyzerError::InvalidId(root));
        }
        let mut resources = HashSet::default();
        let mut pending = vec![root];
        while let Some(id) = pending.pop() {
            if self.resource_type_of(id).is_ok_and(|ty| ty.name == name) {
                resources.insert(id);
            }
            pending.extend(
                self.ref_tree
                    .children(id)
                    .map_err(quent_analyzer::Error::from)?
                    .filter(|child| visible.is_none_or(|ids| ids.contains(child))),
            );
        }
        Ok(resources)
    }

    pub(crate) fn resolve_scope(&self, scope: &EntityScope) -> AnalyzerResult<HashSet<Uuid>> {
        match scope {
            EntityScope::Resource { resource_id } => {
                self.resource_type_of(*resource_id)?;
                Ok([*resource_id].into_iter().collect())
            }
            EntityScope::ResourceGroup {
                resource_group_id,
                resource_type_name,
            } => self.resource_ids_of_type(*resource_group_id, resource_type_name, None),
        }
    }

    pub(crate) fn resource_tree_ui(
        &self,
        visible: &HashSet<Uuid>,
    ) -> AnalyzerResult<ResourceTree<EntityRef>> {
        Ok(self
            .resource_tree_node(self.engine_id, visible)?
            .unwrap_or_else(|| {
                ResourceTree::ResourceGroup(ResourceGroupNode {
                    id: EntityRef::Engine(self.engine_id),
                    children: Vec::new(),
                })
            }))
    }

    fn resource_tree_node(
        &self,
        id: Uuid,
        visible: &HashSet<Uuid>,
    ) -> AnalyzerResult<Option<ResourceTree<EntityRef>>> {
        let entity = self.tree_entities[&id].0;
        let mut children = self
            .ref_tree
            .children(id)
            .map_err(quent_analyzer::Error::from)?
            .filter(|child| visible.contains(child));
        if resource_type_name(entity).is_some() {
            if children.next().is_some() {
                return Err(AnalyzerError::Validation(
                    "UI resource tree cannot represent a resource with children".to_owned(),
                ));
            }
            return Ok(Some(ResourceTree::Resource(ui_entity_ref(entity))));
        }

        let mut nodes = Vec::new();
        for child in children {
            nodes.extend(self.resource_tree_node(child, visible)?);
        }
        Ok((!nodes.is_empty()).then(|| {
            ResourceTree::ResourceGroup(ResourceGroupNode {
                id: ui_entity_ref(entity),
                children: nodes,
            })
        }))
    }
}

impl SimulatorModel {
    pub(crate) fn try_new(engine_id: Uuid, store: SimulatorStore) -> AnalyzerResult<Self> {
        if engine_id.is_nil() {
            return Err(AnalyzerError::Validation(
                "engine id cannot be nil".to_owned(),
            ));
        }
        let mut engine_ids = store.entity_ids::<schema::Engine>()?;
        let Some(first_engine_id) = engine_ids.next() else {
            return Err(SimulatorError::IncompleteEntity(format!(
                "engine {engine_id} has no events"
            ))
            .into());
        };
        if first_engine_id.uuid() != engine_id || engine_ids.next().is_some() {
            return Err(AnalyzerError::Validation(
                "multiple engine instances in one model".to_owned(),
            ));
        }
        drop(engine_ids);
        let ref_tree = store.build_ref_tree_index()?;
        if !ref_tree.roots().eq([engine_id]) {
            return Err(AnalyzerError::Validation(
                "Reference Tree must have the engine as its only root".to_owned(),
            ));
        }
        let mut tree_entities = HashMap::default();
        let mut ancestors = Vec::new();
        schema::walk_tree(
            &ref_tree,
            SimulatorEntityId::Engine(Id::new(engine_id)),
            |entity, depth| {
                ancestors.truncate(depth);
                let id = entity.uuid();
                tree_entities.insert(id, (entity, ancestors.last().copied()));
                ancestors.push(id);
                true
            },
        )?;
        if tree_entities.contains_key(&Uuid::nil()) {
            return Err(AnalyzerError::Validation(
                "entity id cannot be nil".to_owned(),
            ));
        }

        for query in store.entities::<schema::Query>()? {
            validate_fsm(query)?;
        }
        let resource_types = [
            ResourceType::new::<schema::HostMemory>("host_memory"),
            ResourceType::new::<schema::Storage>("storage"),
            ResourceType::new::<schema::GpuMemory>("gpu_memory"),
            ResourceType::new::<schema::TaskExecutorThread>("task_executor_thread"),
            ResourceType::new::<schema::StorageChannel>("storage_channel"),
            ResourceType::new::<schema::PcieChannel>("pcie_channel"),
            ResourceType::new::<schema::NetworkChannel>("network_channel"),
        ]
        .into_iter()
        .map(|declaration| (declaration.name, declaration))
        .collect();

        let mut model = SimulatorModel {
            engine_id,
            ref_tree,
            tree_entities,
            store,
            operator_spans: HashMap::default(),
            resource_types,
            resource_group_types: HashMap::default(),
        };

        for entity in model.store.entities::<schema::Task>()? {
            validate_fsm(entity)?;
            let task = Task::new(entity);
            for (_, _, claim) in task.usages() {
                let resource_type_name = model.resource_type_of(claim.resource_id)?.name;
                let used_by = &mut model
                    .resource_types
                    .get_mut(resource_type_name)
                    .ok_or_else(|| SimulatorError::InvalidTypeName(resource_type_name.to_owned()))?
                    .used_by;
                if used_by.is_empty() {
                    used_by.push(Task::TYPE_NAME);
                }
            }
            if let Some(operator_id) = task.operator_id()
                && let Some(task_span) = task.active_span()
            {
                model
                    .operator_spans
                    .entry(operator_id)
                    .and_modify(|span| *span = span.extend(&task_span))
                    .or_insert(task_span);
            }
        }

        model.resource_group_types = derive_resource_scope_types(&model)?;
        Ok(model)
    }
}
