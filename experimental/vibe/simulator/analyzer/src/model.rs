// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use indexmap::IndexMap;
use quent_analyzer::{
    entity::{EntityHandle, EntityStore, Id},
    fsm::FsmHandle,
    ref_tree::{RefTreeChildOf, RefTreeEntityMarker, RefTreeError, RefTreeIndex},
};
use quent_events::{EntityMarker, EventModel, EventPayload};
use quent_query_engine_analyzer::{
    AnalyzerError, Edge, Operator, Plan, Port, QueryEngineModel, Result,
};
use quent_query_engine_ui::EntityRef;
use quent_resource::{
    Resource,
    analysis::{CapacityDecl, ResourceMarker},
};
use quent_schema::DataType;
use quent_time::{TimeUnixNanoSec, span::SpanUnixNanoSec};
use quent_ui::{
    entities::request::EntityScope,
    fsm::FsmTypeSelection,
    resource::{ResourceGroupNode, ResourceGroupTypeDecl, ResourceTree},
};
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use uuid::Uuid;

use crate::{
    Task, domain,
    error::SimulatorError,
    schema::{
        self, SimulatorEntityId, SimulatorStore, engine::EngineEvents, gpu::GpuEvents,
        gpu_memory::GpuMemoryEvents, host_memory::HostMemoryEvents, network::NetworkEvents,
        network_channel::NetworkChannelEvents, pcie_channel::PcieChannelEvents,
        storage::StorageEvents, storage_channel::StorageChannelEvents,
        task_executor::TaskExecutorEvents, task_executor_thread::TaskExecutorThreadEvents,
    },
    view::SimulatorModelQueryView,
};

fn validate_fsm(fsm: &impl FsmHandle) -> Result<()> {
    if !fsm.is_valid() {
        let id = fsm.id().uuid();
        return Err(AnalyzerError::Validation(format!(
            "FSM {id} has an invalid or incomplete transition sequence",
        )));
    }
    Ok(())
}

fn resource<E: ResourceMarker>() -> (&'static str, &'static [CapacityDecl]) {
    (E::Payload::NAME, E::CAPACITIES)
}

fn task_resources() -> Result<HashSet<String>> {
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
        SimulatorEntityId::Task(_)
        | SimulatorEntityId::Process(_)
        | SimulatorEntityId::QuentNvtxCapture(_) => EntityRef::Application {
            type_name: entity.type_name(),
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

/// A model of the simulator engine.
pub struct SimulatorModel {
    pub(crate) nvtx: HashMap<Uuid, quent_nvtx_analyzer::NvtxModel>,
    engine_id: Id<schema::Engine>,
    pub(crate) store: SimulatorStore,
    pub(crate) ref_tree: RefTreeIndex,
    resource_tree_entities: HashMap<Uuid, (SimulatorEntityId, Option<Uuid>)>,
    operator_spans: HashMap<Id<schema::Operator>, SpanUnixNanoSec>,
    pub(crate) resource_types: IndexMap<&'static str, &'static [CapacityDecl]>,
    task_resources: HashSet<String>,
    pub(crate) resource_group_types: HashMap<String, ResourceGroupTypeDecl>,
}

impl QueryEngineModel for SimulatorModel {
    type EngineId = Id<schema::Engine>;
    type QueryId = Id<schema::Query>;
    type WorkerId = Id<schema::Worker>;
    type PlanId = Id<schema::Plan>;
    type OperatorId = Id<schema::Operator>;
    type PortId = Id<schema::Port>;

    fn engine(&self) -> Self::EngineId {
        self.engine_id
    }

    fn time_span(&self) -> SpanUnixNanoSec {
        self.store
            .time_span()
            .expect("the model contains at least one engine event")
    }

    fn queries(&self) -> Result<impl Iterator<Item = Self::QueryId>> {
        Ok(self.store.entity_ids::<schema::Query>()?)
    }

    fn query_epoch(&self, query_id: Self::QueryId) -> Result<TimeUnixNanoSec> {
        Ok(self.lookup(query_id)?.earliest_timestamp())
    }

    fn query_plans(
        &self,
        query_id: Self::QueryId,
    ) -> Result<impl Iterator<Item = Plan<Self::PlanId, Self::QueryId, Self::WorkerId>>> {
        Ok(self
            .child_events::<_, schema::Plan>(query_id)?
            .map(domain::plan))
    }

    fn plan(
        &self,
        plan_id: Self::PlanId,
    ) -> Result<Plan<Self::PlanId, Self::QueryId, Self::WorkerId>> {
        Ok(domain::plan(self.lookup(plan_id)?))
    }

    fn plan_operators(
        &self,
        plan_id: Self::PlanId,
    ) -> Result<impl Iterator<Item = Operator<'_, Self::OperatorId, Self::PlanId>>> {
        Ok(self
            .child_events::<_, schema::Operator>(plan_id)?
            .map(domain::operator))
    }

    fn plan_edges(&self, id: Self::PlanId) -> Result<impl Iterator<Item = Edge<Self::PortId>>> {
        Ok(domain::plan_edges(self.lookup(id)?))
    }

    fn operator(
        &self,
        operator_id: Self::OperatorId,
    ) -> Result<Operator<'_, Self::OperatorId, Self::PlanId>> {
        Ok(domain::operator(self.lookup(operator_id)?))
    }

    fn operator_ports(
        &self,
        operator_id: Self::OperatorId,
    ) -> Result<impl Iterator<Item = Port<Self::PortId, Self::OperatorId>>> {
        Ok(self
            .child_events::<_, schema::Port>(operator_id)?
            .map(domain::port))
    }

    fn operator_active_span(&self, id: Self::OperatorId) -> Option<SpanUnixNanoSec> {
        self.operator_spans.get(&id).copied()
    }

    fn port(&self, port_id: Self::PortId) -> Result<Port<Self::PortId, Self::OperatorId>> {
        Ok(domain::port(self.lookup(port_id)?))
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
    /// Returns a stored handle or [`AnalyzerError::InvalidId`] if `id` does
    /// not identify an entity of type `E`.
    pub(crate) fn lookup<E>(
        &self,
        id: Id<E>,
    ) -> Result<<SimulatorStore as EntityStore<E>>::Handle<'_>>
    where
        E: EntityMarker,
        SimulatorStore: EntityStore<E, Error = quent_analyzer::Error>,
    {
        let uuid = id.uuid();
        self.store.entity(id)?.ok_or(AnalyzerError::InvalidId(uuid))
    }

    fn child_events<Parent, Child>(
        &self,
        parent_id: Id<Parent>,
    ) -> Result<impl Iterator<Item = <SimulatorStore as EntityStore<Child>>::Handle<'_>>>
    where
        Parent: RefTreeEntityMarker,
        Child: RefTreeChildOf<Parent>,
        SimulatorStore: EntityStore<Child, Error = quent_analyzer::Error>,
    {
        let parent = self
            .ref_tree
            .ref_tree(parent_id)
            .map_err(|error| match error {
                RefTreeError::MissingEntity(id) => AnalyzerError::InvalidId(id),
                other => quent_analyzer::Error::from(other).into(),
            })?;
        Ok(parent.children::<Child>().map(|child| {
            self.lookup(child.entity_id())
                .expect("the reference tree was built from this immutable store")
        }))
    }

    pub(crate) fn engine_events(&self) -> Result<impl EngineEvents> {
        self.lookup(self.engine_id)
    }

    pub(crate) fn tasks(&self) -> Result<impl Iterator<Item = Task<'_>>> {
        Ok(self.store.entities::<schema::Task>()?.map(Task::new))
    }

    pub(crate) fn task(&self, id: Id<schema::Task>) -> Result<Option<Task<'_>>> {
        Ok(self.store.entity(id)?.map(Task::new))
    }

    pub(crate) fn query_view(
        &self,
        query_id: Id<schema::Query>,
    ) -> Result<SimulatorModelQueryView<'_>> {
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

    pub(crate) fn resource_capacities_of(&self, id: Uuid) -> Result<&'static [CapacityDecl]> {
        self.resource_tree_entities
            .get(&id)
            .and_then(|(entity, _)| self.resource_types.get(entity.type_name()))
            .copied()
            .ok_or(AnalyzerError::InvalidId(id))
    }

    pub(crate) fn resource_capacities(&self, name: &str) -> Result<&'static [CapacityDecl]> {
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
    ) -> Result<HashSet<Uuid>> {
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

    pub(crate) fn resolve_scope(&self, scope: &EntityScope) -> Result<HashSet<Uuid>> {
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
    ) -> Result<ResourceTree<EntityRef>> {
        Ok(self
            .resource_tree_node(self.engine_id.uuid(), visible)?
            .unwrap_or_else(|| {
                ResourceTree::ResourceGroup(ResourceGroupNode {
                    id: EntityRef::Engine(self.engine_id.uuid()),
                    children: Vec::new(),
                })
            }))
    }

    fn resource_tree_node(
        &self,
        id: Uuid,
        visible: &HashSet<Uuid>,
    ) -> Result<Option<ResourceTree<EntityRef>>> {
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
    pub(crate) fn try_new(engine_id: Id<schema::Engine>, store: SimulatorStore) -> Result<Self> {
        if engine_id.uuid().is_nil() {
            return Err(AnalyzerError::Validation(
                "engine id cannot be nil".to_owned(),
            ));
        }
        let mut engine_ids = store.entity_ids::<schema::Engine>()?;
        let Some(first_engine_id) = engine_ids.next() else {
            return Err(SimulatorError::IncompleteEntity(format!(
                "engine {} has no events",
                engine_id.uuid()
            ))
            .into());
        };
        if engine_ids.next().is_some() {
            return Err(AnalyzerError::Validation(
                "multiple engine instances in one model".to_owned(),
            ));
        }
        if first_engine_id != engine_id {
            return Err(AnalyzerError::Validation(format!(
                "expected engine {}, found {}",
                engine_id.uuid(),
                first_engine_id.uuid()
            )));
        }
        drop(engine_ids);
        let ref_tree = store.build_ref_tree_index()?;
        let mut roots = vec![engine_id.uuid()];
        roots.extend(store.entity_ids::<schema::Process>()?.map(|id| id.uuid()));
        roots.extend(
            store
                .entity_ids::<schema::quent::nvtx::Capture>()?
                .map(|id| id.uuid()),
        );
        let roots: HashSet<_> = roots.into_iter().collect();
        if ref_tree.roots().collect::<HashSet<_>>() != roots {
            return Err(AnalyzerError::Validation(
                "Reference Tree roots must be the engine, OS processes, and NVTX captures"
                    .to_owned(),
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
        schema::walk_tree(
            &ref_tree,
            SimulatorEntityId::Engine(engine_id),
            |entity, depth| {
                // Tasks use resources, but the simulator declares all resources outside queries.
                if matches!(entity, SimulatorEntityId::Query(_)) {
                    return false;
                }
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

        for query in store.entities::<schema::Query>()? {
            validate_fsm(query)?;
        }

        let nvtx = store
            .entities::<schema::quent::nvtx::Capture>()?
            .map(|capture| {
                let events = capture
                    .event_sequence()
                    .events()
                    .iter()
                    .map(|event| (event.timestamp, &event.data));
                (
                    capture.id().uuid(),
                    quent_nvtx_analyzer::NvtxModelBuilder::build_ordered(events),
                )
            })
            .collect();
        let mut model = SimulatorModel {
            nvtx,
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
