//! Server-side selection for Workspace replication. Roblox documents the scope, target radius,
//! persistent and atomic models, and stream-out policies at https://create.roblox.com/docs/workspace/streaming.
//! The deterministic approximation here tests the parts' oriented boxes against the focus spheres.
//! A server without a focus keeps its previous unrestricted view, as client simulation does.

use glam::Vec3;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{Bridge, Change, ClassId, Engine, InstanceId, NameId, Reflection, State, Value};
use crate::world::{frame, gravity, joints};

pub(super) struct Streaming {
    workspace: InstanceId,
    part: ClassId,
    model: ClassId,
    cframe: NameId,
    size: NameId,
    character: NameId,
    primary: NameId,
    focus: NameId,
    mode: NameId,
    radius: f32,
    opportunistic: bool,
    /// Roots withheld from a client, a bit per client. Descendants follow their root.
    outside: FxHashMap<InstanceId, u64>,
    /// The low-memory policy keeps regions already seen in the absence of memory pressure.
    seen: FxHashMap<InstanceId, u64>,
    foci: Vec<Vec3>,
    stack: Vec<InstanceId>,
    units: Vec<InstanceId>,
    parts: Vec<InstanceId>,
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
        Some(Self {
            workspace, part: reflection.class_id("BasePart")?, model: reflection.class_id("Model")?,
            cframe: name("CFrame")?, size: name("Size")?, character: name("Character")?,
            primary: name("PrimaryPart")?, focus: name("ReplicationFocus")?, mode: name("ModelStreamingMode")?,
            radius, opportunistic: policy.is_some_and(|item| &*reflection.enum_item_info(item).name == "Opportunistic"),
            outside: Default::default(), seen: Default::default(), foci: Vec::new(), stack: Vec::new(),
            units: Vec::new(), parts: Vec::new(), active: Default::default(), withheld: Default::default(),
        })
    }

    pub(super) fn changed(&self, log: &[Change]) -> bool {
        log.iter().any(|change| match change {
            Change::Focus | Change::Moved { .. } => true,
            Change::Prop(_, name, _) => [self.cframe, self.size, self.character, self.primary, self.focus, self.mode].contains(name),
            _ => false,
        })
    }

    pub(super) fn mask(&self, id: InstanceId) -> u64 {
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

    fn gather(&mut self, state: &State, reflection: &Reflection, player: InstanceId) {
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
        self.units.clear();
        self.parts.clear();
        self.active.clear();
        if self.foci.is_empty() {
            return;
        }
        self.stack.extend(state.dom.at(self.workspace).children.iter().copied());
        while let Some(node) = self.stack.pop() {
            let instance = state.dom.at(node);
            if character == Some(node) {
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
                let mode = state.dom.raw_get(node, self.mode).and_then(Value::as_enum).map(|item| &*reflection.enum_item_info(item).name);
                match mode {
                    Some("Persistent") => continue,
                    Some("Atomic" | "PersistentPerPlayer") => {
                        let mut parts = state.dom.descendants(node).into_iter().filter(|&part| reflection.class(state.dom.at(part).class).is_a(self.part)).peekable();
                        if parts.peek().is_some() {
                            self.units.push(node);
                            if parts.any(|part| self.near(state, part)) {
                                self.active.insert(node);
                            }
                        }
                        continue;
                    }
                    _ => {}
                }
            }
            self.stack.extend(instance.children.iter().copied());
        }
    }

    /// Re-evaluate the roots for one client. Changes to focus or position may put a whole subtree
    /// in or out of view without changing its server parent. The usual hide/reveal path handles both.
    pub(super) fn update(&mut self, state: &mut State, reflection: &Reflection, link: &Bridge, changes: &mut Vec<InstanceId>) {
        let Some((player, _)) = link.player.get().filter(|(player, _)| state.dom.get(*player).is_some()) else { return };
        let bit = link.bit.get();
        self.gather(state, reflection, player);
        for &part in &self.parts {
            if self.active.contains(&part) {
                continue;
            }
            let assembly = joints::assembly_parts(state, reflection, part);
            if assembly.iter().any(|member| self.active.contains(member)) {
                self.active.extend(assembly.iter().copied());
            }
        }
        self.withheld.clear();
        for &id in &self.units {
            if self.active.contains(&id) {
                if !self.opportunistic {
                    *self.seen.entry(id).or_default() |= bit;
                }
            } else if self.seen.get(&id).copied().unwrap_or_default() & bit == 0 {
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
