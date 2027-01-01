//! Server-side selection for Workspace replication. Roblox documents the scope, target radius,
//! persistent and atomic models, and stream-out policies at https://create.roblox.com/docs/workspace/streaming.
//! The deterministic approximation here tests the parts' oriented boxes against the focus spheres.
//! A player with no focus is sent nothing spatial (https://create.roblox.com/docs/workspace/streaming/techniques: "the client's
//! character hasn't spawned yet, so there's no replication focus, and the spatial map instance never streams in").

use glam::Vec3;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{Bridge, Change, ClassId, Engine, InstanceId, NameId, Reflection, State, Value, Withheld};
use crate::world::{frame, gravity, joints};

#[doc(hidden)]
pub struct Streaming {
    workspace: InstanceId,
    part: ClassId,
    model: ClassId,
    terrain: Option<ClassId>,
    cframe: NameId,
    anchored: NameId,
    size: NameId,
    character: NameId,
    primary: NameId,
    focus: NameId,
    mode: NameId,
    radius: f32,
    opportunistic: bool,
    /// ModelStreamingBehavior Improved: a model with parts comes with the first of them and goes with the last
    improved: bool,
    /// Roots withheld from a client, a bit per client. Descendants follow their root.
    outside: FxHashMap<InstanceId, u64>,
    /// Roots a client has, a bit per client: the low-memory policy keeps them in the absence of memory pressure, any policy while
    /// the player has no focus.
    seen: FxHashMap<InstanceId, u64>,
    foci: Vec<Vec3>,
    stack: Vec<InstanceId>,
    units: Vec<InstanceId>,
    parts: Vec<InstanceId>,
    /// The Improved models that hold parts, outermost first
    holders: Vec<InstanceId>,
    /// The persistent models
    persistent: Vec<InstanceId>,
    active: FxHashSet<InstanceId>,
    withheld: FxHashSet<InstanceId>,
}

impl Streaming {
    pub(super) fn new(server: &Engine) -> Option<Self> {
        let reflection = &server.reflection;
        let name = |key| reflection.name_id(key);
        let workspace = server.world().workspace;
        let state = server.state.borrow();
        if state.dom.boolean(workspace, name("StreamingEnabled")?) != Some(true) {
            return None;
        }
        let radius = state.dom.number(workspace, name("StreamingTargetRadius")?).unwrap_or(1024.0) as f32;
        let policy = state.dom.raw_get(workspace, name("StreamOutBehavior")?).and_then(Value::as_enum);
        let behavior = name("ModelStreamingBehavior").and_then(|key| state.dom.raw_get(workspace, key)).and_then(Value::as_enum);
        Some(Self {
            terrain: reflection.class_id("Terrain"), anchored: name("Anchored")?,
            improved: behavior.is_some_and(|item| &*reflection.enum_item_info(item).name == "Improved"),
            holders: Vec::new(), persistent: Vec::new(),
            workspace, part: reflection.class_id("BasePart")?, model: reflection.class_id("Model")?,
            cframe: name("CFrame")?, size: name("Size")?, character: name("Character")?,
            primary: name("PrimaryPart")?, focus: name("ReplicationFocus")?, mode: name("ModelStreamingMode")?,
            radius, opportunistic: policy.is_some_and(|item| &*reflection.enum_item_info(item).name == "Opportunistic"),
            outside: Default::default(), seen: Default::default(), foci: Vec::new(), stack: Vec::new(),
            units: Vec::new(), parts: Vec::new(), active: Default::default(), withheld: Default::default(),
        })
    }

    #[doc(hidden)]
    pub fn changed(&self, log: &[Change]) -> bool {
        log.iter().any(|change| match change {
            Change::Focus | Change::Moved { .. } | Change::Stands(_) => true,
            Change::Prop(_, name, _) => [self.cframe, self.size, self.character, self.primary, self.focus, self.mode].contains(name),
            _ => false,
        })
    }

    #[doc(hidden)]
    pub fn mask(&self, id: InstanceId) -> u64 {
        self.outside.get(&id).copied().unwrap_or(0)
    }

    fn near(&self, state: &State, part: InstanceId) -> bool {
        let pose = frame::affine_of(state.dom.raw_get(part, self.cframe));
        let half = state.dom.raw_get(part, self.size).and_then(frame::vector_of).unwrap_or_default() * 0.5;
        self.foci.iter().any(|&focus| {
            let local = pose.matrix3.transpose() * (focus - Vec3::from(pose.translation));
            let offset = (local.abs() - half).max(Vec3::ZERO);
            offset.length_squared() <= self.radius * self.radius
        })
    }

    fn gather(&mut self, state: &State, reflection: &Reflection, withheld: &Withheld, player: InstanceId) {
        let reference = |id, name| state.dom.raw_get(id, name).and_then(Value::as_instance).filter(|&id| state.dom.get(id).is_some());
        let character = reference(player, self.character);
        let main = reference(player, self.focus).or_else(|| {
            let model = character?;
            reference(model, self.primary).or_else(|| state.dom.find_child(model, b"HumanoidRootPart"))
        });
        self.foci.clear();
        for id in main.into_iter().chain(gravity::added_foci(state, player)) {
            if state.dom.get(id).is_some_and(|instance| reflection.class(instance.class).is_a(self.part)) {
                self.foci.push(frame::affine_of(state.dom.raw_get(id, self.cframe)).translation.into());
            }
        }
        self.foci.extend(gravity::requested_foci(state, player));
        self.units.clear();
        self.parts.clear();
        self.holders.clear();
        self.persistent.clear();
        self.active.clear();
        self.stack.extend(state.dom.at(self.workspace).children.iter().copied());
        while let Some(node) = self.stack.pop() {
            let instance = state.dom.at(node);
            // (what stays on the server is in no client's view: nothing of it streams)
            if character == Some(node) || Some(instance.class) == self.terrain || withheld.holds(state, reflection, node) {
                continue;
            }
            let class = reflection.class(instance.class);
            if class.is_a(self.part) {
                self.parts.push(node);
                self.units.push(node);
                if self.near(state, node) {
                    self.active.insert(node);
                }
                continue;
            }
            if class.is_a(self.model) {
                let mode_of = |node| state.dom.raw_get(node, self.mode).and_then(Value::as_enum).map(|item| &*reflection.enum_item_info(item).name);
                let mode = mode_of(node);
                let named = mode == Some("PersistentPerPlayer") && state.persistent_players.get(&node).is_some_and(|players| players.contains(&player));
                match mode {
                    Some("Persistent") => {
                        self.persistent.push(node);
                        continue;
                    }
                    Some("Atomic" | "PersistentPerPlayer") => {
                        // (a persistent model in an atomic one makes that as persistent)
                        if named || state.dom.descendants(node).into_iter().any(|inner| {
                            reflection.class(state.dom.at(inner).class).is_a(self.model) && match mode_of(inner) {
                                Some("Persistent") => true,
                                Some("PersistentPerPlayer") => state.persistent_players.get(&inner).is_some_and(|players| players.contains(&player)),
                                _ => false,
                            }
                        }) {
                            self.persistent.push(node);
                            continue;
                        }
                        let mut parts = state.dom.descendants(node).into_iter().filter(|&part| reflection.class(state.dom.at(part).class).is_a(self.part)).peekable();
                        if parts.peek().is_some() {
                            self.units.push(node);
                            if parts.any(|part| self.near(state, part)) {
                                self.active.insert(node);
                            }
                        }
                        continue;
                    }
                    _ if self.improved && state.dom.descendants(node).into_iter().any(|part| reflection.class(state.dom.at(part).class).is_a(self.part)) => self.holders.push(node),
                    _ => {}
                }
            }
            self.stack.extend(instance.children.iter().copied());
        }
    }

    /// Re-evaluate the roots for one client. Changes to focus or position may put a whole subtree
    /// in or out of view without changing its server parent. The usual hide/reveal path handles both.
    #[doc(hidden)]
    pub fn update(&mut self, state: &mut State, reflection: &Reflection, withheld: &Withheld, link: &Bridge, changes: &mut Vec<InstanceId>) {
        let Some((player, _)) = link.player.get().filter(|(player, _)| state.dom.get(*player).is_some()) else { return };
        let bit = link.bit.get();
        self.gather(state, reflection, withheld, player);
        for &part in &self.parts {
            if self.active.contains(&part) {
                continue;
            }
            // (an anchored one's parts stream each on its own)
            let assembly = joints::assembly_parts(state, reflection, part);
            if assembly.iter().any(|member| self.active.contains(member)) && !assembly.iter().any(|&member| state.dom.boolean(member, self.anchored) == Some(true)) {
                self.active.extend(assembly.iter().copied());
            }
        }
        // (an Improved model is in while something in it is)
        if !self.holders.is_empty() {
            let here = self.units.iter().copied().filter(|id| self.active.contains(id) || (!self.opportunistic || self.foci.is_empty()) && self.seen.get(id).copied().unwrap_or_default() & bit != 0);
            let inner: Vec<InstanceId> = here.chain(self.persistent.iter().copied()).collect();
            for id in inner {
                let mut at = state.dom.parent_of(id);
                while let Some(above) = at.filter(|&above| above != self.workspace) {
                    if self.holders.contains(&above) && !self.active.insert(above) {
                        break;
                    }
                    at = state.dom.parent_of(above);
                }
            }
            let mut units = std::mem::take(&mut self.holders);
            units.append(&mut self.units);
            self.units = units;
        }
        // (a model persistent for the player no more is one it has)
        for &id in &self.persistent {
            *self.seen.entry(id).or_default() |= bit;
        }
        self.withheld.clear();
        for &id in &self.units {
            if self.active.contains(&id) {
                *self.seen.entry(id).or_default() |= bit;
            } else if self.seen.get(&id).copied().unwrap_or_default() & bit == 0 || self.opportunistic && !self.foci.is_empty() {
                // (with no focus, a character between two spawns, the player keeps what it has)
                if let Some(seen) = self.seen.get_mut(&id) {
                    *seen &= !bit;
                }
                self.withheld.insert(id);
                if self.mask(id) & bit == 0 {
                    changes.push(id);
                    *self.outside.entry(id).or_default() |= bit;
                }
            }
        }
        self.outside.retain(|&id, mask| {
            if *mask & bit != 0 && !self.withheld.contains(&id) {
                *mask &= !bit;
                changes.push(id);
            }
            *mask != 0
        });
        self.seen.retain(|&id, _| state.dom.get(id).is_some());
    }
}
