//! What the crate `engine` has of `loopback::sendable`, which itself is in `kinds`

use super::*;
use std::sync::Arc;
use super::super::bridge::Msg;
use super::super::bridge::Node;

/// A plan's props table as a batch carries it ([`crate::project::PlanProps::sent`])
type SPlan = (Arc<crate::project::ModelPlan>, Option<Arc<crate::Reflection>>);

/// A [`Node`] another thread can own
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct SNode {
    id: InstanceId,
    class: crate::ClassId,
    parent: Option<u32>,
    props: Vec<(crate::NameId, SValue)>,
    plan_props: Option<(SPlan, u32)>,
    /// The Name the node's instance stores, which the sender's table holds ([`crate::project::PlanProps::sent_name`])
    plan_name: Option<SValue>,
    attributes: Vec<(SStr, SValue)>,
    plan_attributes: Option<(SPlan, u32)>,
    tags: Vec<SStr>,
    source: Option<SSource>,
    mesh: Option<crate::meshes_collision::SentBinding>,
    solid: Option<crate::project::Unmodeled>,
    json: bool,
    studio: crate::dom::StudioNode,
    studio_flags: u16,
    waits: Vec<String>,
}

/// What the receiving side keeps while it makes a batch's messages again: one table for each plan, as the sender's instances of
/// a plan share one, and the receiver's engine state its mesh bindings are made in
#[doc(hidden)]
pub struct Making<'a> {
    #[doc(hidden)]
    pub state: Option<&'a crate::State>,
    tables: rustc_hash::FxHashMap<usize, std::rc::Rc<crate::project::PlanProps>>,
}

impl<'a> Making<'a> {
    pub fn new(state: Option<&'a crate::State>) -> Self {
        Making { state, tables: Default::default() }
    }

    fn table(&mut self, (plan, reflection): &SPlan) -> std::rc::Rc<crate::project::PlanProps> {
        let key = Arc::as_ptr(plan) as *const u8 as usize;
        self.tables.entry(key).or_insert_with(|| std::rc::Rc::new(crate::project::PlanProps::of_sent(plan.clone(), reflection.clone()))).clone()
    }
}

impl SNode {
    #[doc(hidden)]
    pub fn of(node: &Node) -> Self {
        SNode {
            id: node.id,
            class: node.class,
            parent: node.parent,
            props: node.props.iter().map(|(name, value)| (*name, SValue::of(value))).collect(),
            plan_props: node.plan_props.as_ref().map(|(table, at)| (table.sent(), *at)),
            plan_name: node.plan_props.as_ref().and_then(|(table, at)| table.sent_name(*at)).map(|name| SValue::of(&name)),
            attributes: node.attributes.iter().map(|(name, value)| (SStr::of(name), SValue::of(value))).collect(),
            plan_attributes: node.plan_attributes.as_ref().map(|(table, at)| (table.sent(), *at)),
            tags: node.tags.iter().map(SStr::of).collect(),
            source: node.source.as_ref().map(SSource::of),
            mesh: node.mesh.as_ref().map(crate::meshes_collision::Binding::sent),
            solid: node.solid.clone(),
            json: node.json,
            studio: node.studio,
            studio_flags: node.studio_flags,
            waits: node.waits.clone(),
        }
    }

    #[doc(hidden)]
    pub fn made(&self, making: &mut Making<'_>) -> Node {
        Node {
            id: self.id,
            class: self.class,
            parent: self.parent,
            props: self.props.iter().map(|(name, value)| (*name, value.made())).collect(),
            // (the receiver's table takes the node as the sender's had it: its Name and values)
            plan_props: self.plan_props.as_ref().map(|(plan, at)| {
                let table = making.table(plan);
                table.take_sent(*at, self.plan_name.as_ref().map(SValue::made));
                (table, *at)
            }),
            attributes: self.attributes.iter().map(|(name, value)| (name.made(), value.made())).collect(),
            plan_attributes: self.plan_attributes.as_ref().map(|(plan, at)| (making.table(plan), *at)),
            tags: self.tags.iter().map(SStr::made).collect(),
            source: self.source.as_ref().map(SSource::made),
            mesh: self.mesh.as_ref().map(|sent| crate::meshes_collision::received(making.state, sent)),
            solid: self.solid.clone(),
            json: self.json,
            studio: self.studio,
            studio_flags: self.studio_flags,
            waits: self.waits.clone(),
        }
    }
}

/// A [`Msg`] another thread can own
#[derive(Clone)]
#[doc(hidden)]
pub enum SMsg {
    Tree { parent: InstanceId, nodes: Vec<SNode>, groups: Box<[(u32, crate::services::physics::Snapshot)]> },
    Parent { id: InstanceId, parent: Option<InstanceId> },
    Detach { id: InstanceId },
    Prop { id: InstanceId, name: crate::NameId, value: SValue, told: super::super::replicate::in_kinds::Told },
    SeatsBack { id: InstanceId, node: u32 },
    Mesh { id: InstanceId, binding: crate::meshes_collision::SentBinding, count: usize },
    Attr { id: InstanceId, name: SStr, value: SValue },
    Attributes { id: InstanceId, attributes: Vec<(SStr, SValue)> },
    Tag { id: InstanceId, tag: SStr, added: bool },
    Destroy { id: InstanceId },
    Event { remote: InstanceId, args: Box<[SWire]> },
    Invoke { remote: InstanceId, call: u32, args: Box<[SWire]> },
    Return { call: u32, result: Result<Box<[SWire]>, String> },
    Fire { id: InstanceId, name: crate::NameId, values: Vec<SValue>, alone: bool },
    CollisionGroups(Box<crate::services::physics::Snapshot>),
    Terrain(Box<crate::world::terrain::Changes>),
    WorldGroups { id: InstanceId, snapshot: Box<crate::services::physics::Snapshot> },
    Track(Box<STrack>),
    Tool { tool: InstanceId, act: super::super::bridge::ToolAct },
    Sound { sound: InstanceId, theirs: Option<InstanceId>, act: super::super::bridge::SoundAct },
    Physics(Box<crate::world::ownership::Packet>),
    Camera(Box<crate::world::camera_state::CameraState>),
    Import { id: InstanceId, root: Box<SNode>, nodes: Vec<SNode>, groups: Vec<(u32, crate::services::physics::Snapshot)>, removed: Vec<InstanceId> },
}

impl SMsg {
    pub fn of(message: &Msg) -> Self {
        let wires = |args: &[Wire]| args.iter().map(SWire::of).collect::<Box<[SWire]>>();
        match message {
            Msg::Tree { parent, nodes, groups } => SMsg::Tree { parent: *parent, nodes: nodes.iter().map(SNode::of).collect(), groups: groups.clone() },
            Msg::Parent { id, parent } => SMsg::Parent { id: *id, parent: *parent },
            Msg::Detach { id } => SMsg::Detach { id: *id },
            Msg::Prop { id, name, value, told } => SMsg::Prop { id: *id, name: *name, value: SValue::of(value), told: *told },
            Msg::SeatsBack { id, node } => SMsg::SeatsBack { id: *id, node: *node },
            Msg::Mesh { id, binding, count } => SMsg::Mesh { id: *id, binding: binding.sent(), count: *count },
            Msg::Attr { id, name, value } => SMsg::Attr { id: *id, name: SStr::of(name), value: SValue::of(value) },
            Msg::Attributes { id, attributes } => SMsg::Attributes { id: *id, attributes: attributes.iter().map(|(name, value)| (SStr::of(name), SValue::of(value))).collect() },
            Msg::Tag { id, tag, added } => SMsg::Tag { id: *id, tag: SStr::of(tag), added: *added },
            Msg::Destroy { id } => SMsg::Destroy { id: *id },
            Msg::Event { remote, args } => SMsg::Event { remote: *remote, args: wires(args) },
            Msg::Invoke { remote, call, args } => SMsg::Invoke { remote: *remote, call: *call, args: wires(args) },
            Msg::Return { call, result } => SMsg::Return { call: *call, result: result.as_ref().map(|args| wires(args)).map_err(Clone::clone) },
            Msg::Fire { id, name, values, alone } => SMsg::Fire { id: *id, name: *name, values: values.iter().map(SValue::of).collect(), alone: *alone },
            Msg::CollisionGroups(snapshot) => SMsg::CollisionGroups(snapshot.clone()),
            Msg::Terrain(changes) => SMsg::Terrain(changes.clone()),
            Msg::WorldGroups { id, snapshot } => SMsg::WorldGroups { id: *id, snapshot: snapshot.clone() },
            Msg::Track(track) => SMsg::Track(Box::new(STrack { animator: track.animator, asset: SStr::of(&track.asset), op: track.op.clone(), except: track.except })),
            Msg::Tool { tool, act } => SMsg::Tool { tool: *tool, act: *act },
            Msg::Sound { sound, theirs, act } => SMsg::Sound { sound: *sound, theirs: *theirs, act: *act },
            Msg::Physics(packet) => SMsg::Physics(packet.clone()),
            Msg::Camera(camera) => SMsg::Camera(camera.clone()),
            Msg::Import { id, import } => SMsg::Import {
                id: *id,
                root: Box::new(SNode::of(&import.root)),
                nodes: import.nodes.iter().map(SNode::of).collect(),
                groups: import.groups.clone(),
                removed: import.removed.clone(),
            },
        }
    }

    pub fn made(&self, making: &mut Making<'_>) -> Msg {
        let wires = |args: &[SWire]| args.iter().map(SWire::made).collect::<Box<[Wire]>>();
        match self {
            SMsg::Tree { parent, nodes, groups } => Msg::Tree { parent: *parent, nodes: nodes.iter().map(|node| node.made(making)).collect(), groups: groups.clone() },
            SMsg::Parent { id, parent } => Msg::Parent { id: *id, parent: *parent },
            SMsg::Detach { id } => Msg::Detach { id: *id },
            SMsg::Prop { id, name, value, told } => Msg::Prop { id: *id, name: *name, value: value.made(), told: *told },
            SMsg::SeatsBack { id, node } => Msg::SeatsBack { id: *id, node: *node },
            SMsg::Mesh { id, binding, count } => Msg::Mesh { id: *id, binding: crate::meshes_collision::received(making.state, binding), count: *count },
            SMsg::Attr { id, name, value } => Msg::Attr { id: *id, name: name.made(), value: value.made() },
            SMsg::Attributes { id, attributes } => Msg::Attributes { id: *id, attributes: attributes.iter().map(|(name, value)| (name.made(), value.made())).collect() },
            SMsg::Tag { id, tag, added } => Msg::Tag { id: *id, tag: tag.made(), added: *added },
            SMsg::Destroy { id } => Msg::Destroy { id: *id },
            SMsg::Event { remote, args } => Msg::Event { remote: *remote, args: wires(args) },
            SMsg::Invoke { remote, call, args } => Msg::Invoke { remote: *remote, call: *call, args: wires(args) },
            SMsg::Return { call, result } => Msg::Return { call: *call, result: result.as_ref().map(|args| wires(args)).map_err(Clone::clone) },
            SMsg::Fire { id, name, values, alone } => Msg::Fire { id: *id, name: *name, values: values.iter().map(SValue::made).collect(), alone: *alone },
            SMsg::CollisionGroups(snapshot) => Msg::CollisionGroups(snapshot.clone()),
            SMsg::Terrain(changes) => Msg::Terrain(changes.clone()),
            SMsg::WorldGroups { id, snapshot } => Msg::WorldGroups { id: *id, snapshot: snapshot.clone() },
            SMsg::Track(track) => Msg::Track(Box::new(crate::animation::TrackMsg { animator: track.animator, asset: track.asset.made(), op: track.op.clone(), except: track.except })),
            SMsg::Tool { tool, act } => Msg::Tool { tool: *tool, act: *act },
            SMsg::Sound { sound, theirs, act } => Msg::Sound { sound: *sound, theirs: *theirs, act: *act },
            SMsg::Physics(packet) => Msg::Physics(packet.clone()),
            SMsg::Camera(camera) => Msg::Camera(camera.clone()),
            SMsg::Import { id, root, nodes, groups, removed } => Msg::Import {
                id: *id,
                import: Box::new(super::super::bridge::Deferred {
                    root: root.made(making),
                    nodes: nodes.iter().map(|node| node.made(making)).collect(),
                    groups: groups.clone(),
                    removed: removed.clone(),
                }),
            },
        }
    }
}
