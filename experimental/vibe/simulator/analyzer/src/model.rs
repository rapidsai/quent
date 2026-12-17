// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use crate::error::SimulatorError;

use indexmap::IndexMap;
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};

use crate::schema::{
    self, SimulatorEntityId, SimulatorStore, gpu::GpuEvents, gpu_memory::GpuMemoryEvents,
    host_memory::HostMemoryEvents, network::NetworkEvents, network_channel::NetworkChannelEvents,
    pcie_channel::PcieChannelEvents, storage::StorageEvents, storage_channel::StorageChannelEvents,
    task_executor::TaskExecutorEvents, task_executor_thread::TaskExecutorThreadEvents,
};
use quent_analyzer::ref_tree::{RefTreeIndex, RefTreeNode};
use quent_analyzer::{
    EntityHandle,
    entity::{EntityStore, Id, native::NativeEntity},
};
use quent_events::{EventModel, EventPayload};
use quent_query_engine_analyzer::QueryEngineModel;
use quent_query_engine_analyzer::{AnalyzerError, AnalyzerResult};
use quent_query_engine_ui::EntityRef;
use quent_resource::{
    Resource,
    analysis::{CapacityDecl, ResourceMarker},
};
use quent_schema::DataType;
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

fn resource<E: ResourceMarker>() -> (&'static str, &'static [CapacityDecl]) {
    (E::Payload::NAME, E::CAPACITIES)
}

fn task_resources() -> AnalyzerResult<HashSet<String>> {
    let schema = schema::Simulator::schema();
    let task = schema
        .entities()
        .find(|entity| entity.path() == Task::TYPE_NAME)
        .ok_or(SimulatorError::BrokenImpl(
            "missing Task in simulator schema",
        ))?;
    let mut resources = HashSet::default();
    for field in task.events().flat_map(|event| event.fields()) {
        let mut ty = field.ty();
        while let DataType::Option(inner)
        | DataType::List(inner)
        | DataType::EntityRef {
            data: Some(inner), ..
        } = ty
        {
            ty = inner;
        }
        if let DataType::Record(path) = ty
            && let Some(record) = schema.record(path)
            && let Some(Resource::Usage { resource }) =
                Resource::try_from_annotations(record.annotations())
                    .map_err(AnalyzerError::Validation)?
        {
            resources.insert(resource.to_string());
        }
    }
    Ok(resources)
}

fn is_resource_group(entity: SimulatorEntityId) -> bool {
    matches!(
        entity,
        SimulatorEntityId::TaskExecutor(_)
            | SimulatorEntityId::Network(_)
            | SimulatorEntityId::Gpu(_)
    )
}

fn derive_resource_scope_types(model: &SimulatorModel) -> HashMap<String, ResourceGroupTypeDecl> {
    let mut declarations = HashMap::<_, HashSet<&str>>::default();
    for resource in model.resources() {
        let mut parent = model.parent_id(resource);
        while let Some(parent_id) = parent {
            let (entity, next_parent) = model.resource_tree_entities[&parent_id];
            parent = next_parent;
            if !model.resource_types.contains_key(entity.type_name()) {
                declarations
                    .entry(entity.type_name())
                    .or_default()
                    .insert(resource.type_name());
            }
        }
    }

    declarations
        .into_iter()
        .map(|(name, resource_names)| {
            let declaration = ResourceGroupTypeDecl {
                name: name.to_owned(),
                display_order: model.fsm_display_order(resource_names.iter().copied()),
                contains_resource_types: model
                    .resource_types
                    .keys()
                    .copied()
                    .filter(|&key| resource_names.contains(key))
                    .map(str::to_owned)
                    .collect(),
            };
            (name.to_owned(), declaration)
        })
        .collect()
}

// The UI has dedicated references for query engine entities. It refers to
// simulator resources and groups by UUID and to tasks by type name and UUID.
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

pub(crate) type OperatorView<'a> = Operator<&'a NativeEntity<schema::Operator>>;

/// A model of the simulator engine.
pub struct SimulatorModel {
    engine_id: Uuid,
    pub(crate) store: SimulatorStore,
    pub(crate) ref_tree: RefTreeIndex,
    resource_tree_entities: HashMap<Uuid, (SimulatorEntityId, Option<Uuid>)>,
    operator_spans: HashMap<Uuid, SpanUnixNanoSec>,
    pub(crate) resource_types: IndexMap<&'static str, &'static [CapacityDecl]>,
    task_resources: HashSet<String>,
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
entity_store!(Query, Query<'a>, |_model, entity| Query::from(entity));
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

    fn query_plans(
        &'store self,
        query_id: Uuid,
    ) -> AnalyzerResult<impl Iterator<Item = Plan<'store>>> {
        Ok(self.query_plan_nodes(query_id.into())?.map(|plan| {
            self.lookup::<schema::Plan>(plan.entity_id())
                .expect("the reference tree was built from this immutable store")
        }))
    }
}

macro_rules! instance_name {
    ($store:expr, $entity:expr, $($kind:ident),+ $(,)?) => {
        match $entity {
            $(SimulatorEntityId::$kind(id) => $store
                .entity(id)
                .ok()
                .flatten()
                .map(|entity| entity.declaration().instance_name().as_str()),)+
            _ => None,
        }
    };
}

impl SimulatorModel {
    pub(crate) fn tasks(&self) -> AnalyzerResult<impl Iterator<Item = Task<'_>>> {
        Ok(self.store.entities::<schema::Task>()?.map(Task::new))
    }

    fn query_plan_nodes(
        &self,
        query_id: Id<schema::Query>,
    ) -> AnalyzerResult<impl Iterator<Item = RefTreeNode<'_, schema::Plan>>> {
        let query = self
            .ref_tree
            .ref_tree(query_id)
            .map_err(quent_analyzer::Error::from)?;
        Ok(query.children::<schema::Plan>())
    }

    pub(crate) fn query_tasks(
        &self,
        query_id: Id<schema::Query>,
    ) -> AnalyzerResult<impl Iterator<Item = Task<'_>>> {
        Ok(self
            .query_plan_nodes(query_id)?
            .flat_map(|plan| plan.children::<schema::Operator>())
            .flat_map(|operator| operator.children::<schema::Task>())
            .map(|task| {
                self.task(task.entity_id())
                    .expect("native store lookups are infallible")
                    .expect("the reference tree was built from this immutable store")
            }))
    }

    pub(crate) fn task(&self, id: Id<schema::Task>) -> AnalyzerResult<Option<Task<'_>>> {
        Ok(self.store.entity(id)?.map(Task::new))
    }

    pub(crate) fn query_view(
        &self,
        query_id: Id<schema::Query>,
    ) -> AnalyzerResult<SimulatorModelQueryView<'_>> {
        SimulatorModelQueryView::try_new(self, query_id)
    }

    pub(crate) fn resource_instance_name(&self, entity: SimulatorEntityId) -> Option<&str> {
        instance_name!(
            self.store,
            entity,
            HostMemory,
            Storage,
            GpuMemory,
            TaskExecutorThread,
            StorageChannel,
            PcieChannel,
            NetworkChannel,
        )
    }

    pub(crate) fn resource_scope_instance_name(&self, entity: SimulatorEntityId) -> Option<&str> {
        instance_name!(self.store, entity, TaskExecutor, Network, Gpu)
    }
}

impl SimulatorModel {
    pub(crate) fn fsm_display_order<'a>(
        &self,
        resources: impl IntoIterator<Item = &'a str>,
    ) -> Vec<FsmTypeSelection> {
        let mut order = vec![FsmTypeSelection::All];
        if resources
            .into_iter()
            .any(|name| self.task_resources.contains(name))
        {
            order.push(FsmTypeSelection::Type(Task::TYPE_NAME.to_owned()));
        }
        order
    }

    pub(crate) fn resource_capacities_of(
        &self,
        id: Uuid,
    ) -> AnalyzerResult<&'static [CapacityDecl]> {
        self.resource_tree_entities
            .get(&id)
            .and_then(|(entity, _)| self.resource_types.get(entity.type_name()))
            .copied()
            .ok_or(AnalyzerError::InvalidId(id))
    }

    pub(crate) fn resource_capacities(
        &self,
        name: &str,
    ) -> AnalyzerResult<&'static [CapacityDecl]> {
        self.resource_types
            .get(name)
            .copied()
            .ok_or_else(|| SimulatorError::InvalidTypeName(name.to_owned()).into())
    }

    pub(crate) fn parent_id(&self, entity: SimulatorEntityId) -> Option<Uuid> {
        self.resource_tree_entities
            .get(&entity.uuid())
            .and_then(|(_, parent)| *parent)
    }

    pub(crate) fn resources(&self) -> impl Iterator<Item = SimulatorEntityId> + '_ {
        self.resource_tree_entities
            .values()
            .map(|&(entity, _)| entity)
            .filter(|entity| self.resource_types.contains_key(entity.type_name()))
    }

    pub(crate) fn resource_groups(&self) -> impl Iterator<Item = SimulatorEntityId> + '_ {
        self.resource_tree_entities
            .values()
            .map(|&(entity, _)| entity)
            .filter(|&entity| is_resource_group(entity))
    }

    pub(crate) fn resource_ids_of_type(
        &self,
        root: Uuid,
        name: &str,
        visible: Option<&HashSet<Uuid>>,
    ) -> AnalyzerResult<HashSet<Uuid>> {
        if visible.is_some_and(|ids| !ids.contains(&root)) {
            return Err(AnalyzerError::InvalidId(root));
        }
        let mut resources = HashSet::default();
        let Some(&(root, _)) = self.resource_tree_entities.get(&root) else {
            // A valid entity outside the resource tree has no resources below it.
            return self
                .ref_tree
                .children(root)
                .map(|_| resources)
                .map_err(|_| AnalyzerError::InvalidId(root));
        };
        if !self.resource_types.contains_key(name) {
            return Ok(resources);
        }
        schema::walk_tree(&self.ref_tree, root, |entity, _| {
            let id = entity.uuid();
            // Both sets include the ancestors of every resource in scope.
            let in_scope = match visible {
                Some(ids) => ids.contains(&id),
                None => self.resource_tree_entities.contains_key(&id),
            };
            if !in_scope {
                return false;
            }
            if entity.type_name() == name {
                resources.insert(id);
            }
            true
        })?;
        Ok(resources)
    }

    pub(crate) fn resolve_scope(&self, scope: &EntityScope) -> AnalyzerResult<HashSet<Uuid>> {
        match scope {
            EntityScope::Resource { resource_id } => {
                self.resource_capacities_of(*resource_id)?;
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
        let Some(&(entity, _)) = self.resource_tree_entities.get(&id) else {
            return Ok(None);
        };
        let mut children = self
            .ref_tree
            .children(id)
            .map_err(quent_analyzer::Error::from)?
            .filter(|child| visible.contains(child));
        if self.resource_types.contains_key(entity.type_name()) {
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

        // Declaration order determines the UI display order within each resource group.
        let resource_types = IndexMap::from([
            resource::<schema::TaskExecutorThread>(),
            resource::<schema::HostMemory>(),
            resource::<schema::GpuMemory>(),
            resource::<schema::NetworkChannel>(),
            resource::<schema::PcieChannel>(),
            resource::<schema::StorageChannel>(),
            resource::<schema::Storage>(),
        ]);

        let mut resource_tree_entities = HashMap::default();
        let mut path = Vec::new();
        let mut has_nil_id = false;
        schema::walk_tree(
            &ref_tree,
            SimulatorEntityId::Engine(Id::new(engine_id)),
            |entity, depth| {
                has_nil_id |= entity.uuid().is_nil();
                path.truncate(depth);
                path.push(entity);
                if is_resource_group(entity) || resource_types.contains_key(entity.type_name()) {
                    let mut parent = None;
                    for &node in &path {
                        let id = node.uuid();
                        resource_tree_entities.entry(id).or_insert((node, parent));
                        parent = Some(id);
                    }
                }
                true
            },
        )?;
        if has_nil_id {
            return Err(AnalyzerError::Validation(
                "entity id cannot be nil".to_owned(),
            ));
        }

        for query in store.entities::<schema::Query>()? {
            validate_fsm(query)?;
        }

        let mut model = SimulatorModel {
            engine_id,
            ref_tree,
            resource_tree_entities,
            store,
            operator_spans: HashMap::default(),
            resource_types,
            task_resources: task_resources()?,
            resource_group_types: HashMap::default(),
        };

        for entity in model.store.entities::<schema::Task>()? {
            validate_fsm(entity)?;
            let task = Task::new(entity);
            for (_, _, claim) in task.usages() {
                model.resource_capacities_of(claim.resource_id)?;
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

        model.resource_group_types = derive_resource_scope_types(&model);
        Ok(model)
    }
}
