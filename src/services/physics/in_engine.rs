//! What the crate `engine` has of `services::physics`, which itself is in `guiserv`

use super::*;
use crate::in_base::RunContext;
use crate::reflection::ClassId;
use crate::reflection::Reflection;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::cell::Cell;
use std::cell::RefCell;

/// What the methods, the part setters and the hooks share: one engine's registries and the names they use.
#[doc(hidden)]
pub struct Groups {
    /// The DataModel's groups
    #[doc(hidden)]
    pub registry: RefCell<Registry>,
    /// Each WorldModel's own groups, by instance, from its first change (one never changed reads as Default alone);
    /// dropped when the instance is freed
    #[doc(hidden)]
    pub models: RefCell<FxHashMap<InstanceId, Registry>>,
    /// Default alone, what a WorldModel with no groups of its own reads: one for every read, not one made for each
    #[doc(hidden)]
    pub default: Registry,
    /// The WorldModels that warned that their own groups are not the ones used (once each)
    #[doc(hidden)]
    pub warned: RefCell<FxHashSet<InstanceId>>,
    /// A loopback server's WorldModels whose groups changed since its last flush, each with whether one of those changes left
    /// them other than Default alone ([`Snapshot::touched`]): its log holds a marker for each ([`Groups::queue_model`])
    #[doc(hidden)]
    pub unsent: RefCell<FxHashMap<InstanceId, bool>>,
    /// The markers logged since the last flush: as many WorldModels as `unsent` has held since (the flush takes out those it
    /// sends), the size [`flush_done`] keeps its table at
    #[doc(hidden)]
    pub logged: Cell<usize>,
    /// A loopback server's registry changed since the frame's last flush: its log holds the one marker that sends it
    /// ([`Groups::replicate`]), and whether a change left it other than Default alone ([`Snapshot::touched`])
    #[doc(hidden)]
    pub queued: Cell<bool>,
    #[doc(hidden)]
    pub touched: Cell<bool>,
    /// The run has touched collision groups: parts' CollisionGroupId follows the registries from now on (the module's notes)
    #[doc(hidden)]
    pub tracking: Cell<bool>,
    /// The last CollisionGroup write changed its part's CollisionGroupId ([`wrote_id`])
    #[doc(hidden)]
    pub wrote_id: Cell<bool>,
    #[doc(hidden)]
    pub world_root: ClassId,
    #[doc(hidden)]
    pub world_model: ClassId,
    #[doc(hidden)]
    pub base_part: ClassId,
    /// The Terrain, a part the broadphase leaves out ([`Groups::resolve_placed`])
    #[doc(hidden)]
    pub terrain: Option<ClassId>,
    /// BasePart.CollisionGroup and CollisionGroupId, WorldModel.UseWorkspaceCollisionGroups
    #[doc(hidden)]
    pub group: NameId,
    #[doc(hidden)]
    pub group_id: NameId,
    #[doc(hidden)]
    pub use_workspace: NameId,
}

impl Groups {
    /// The groups a method called on `id` works on: a WorldModel's own, else the DataModel's (PhysicsService, the Workspace).
    #[doc(hidden)]
    pub fn world(&self, engine: &Engine, id: InstanceId) -> Owner {
        let state = engine.state.borrow();
        let model = state.dom.get(id).is_some_and(|instance| engine.reflection.class(instance.class).is_a(self.world_model));
        if model { Owner::Model(id) } else { Owner::Shared }
    }

    #[doc(hidden)]
    pub fn read<R>(&self, world: Owner, read: impl FnOnce(&Registry) -> R) -> R {
        match world {
            Owner::Shared => read(&self.registry.borrow()),
            Owner::Model(id) => match self.models.borrow().get(&id) {
                Some(registry) => read(registry),
                None => read(&self.default),
            },
        }
    }

    /// A WorldModel's registry is made by its first change: a call that leaves Default alone (an unknown name unregistered or
    /// renamed, a refused CollisionGroupSetCollidable) makes none, so none is sent to a loopback client or copied by Clone.
    /// One it has stays when it is back to Default alone, so a loopback client's copy is sent that too.
    #[doc(hidden)]
    pub fn write<R>(&self, world: Owner, write: impl FnOnce(&mut Registry) -> R) -> R {
        match world {
            Owner::Shared => write(&mut self.registry.borrow_mut()),
            Owner::Model(id) => {
                let mut models = self.models.borrow_mut();
                if let Some(registry) = models.get_mut(&id) {
                    return write(registry);
                }
                let mut registry = Registry::new();
                let result = write(&mut registry);
                if !registry.is_default() {
                    models.insert(id, registry);
                }
                result
            }
        }
    }

    #[doc(hidden)]
    pub fn uses_workspace(&self, state: &State, model: InstanceId) -> bool {
        matches!(state.dom.raw_get(model, self.use_workspace), Some(Value::Bool(true)))
    }

    /// The registry a world's parts take their ids from: a WorldModel with UseWorkspaceCollisionGroups true uses the
    /// DataModel's.
    #[doc(hidden)]
    pub fn used(&self, state: &State, world: Owner) -> Owner {
        match world {
            Owner::Model(model) if self.uses_workspace(state, model) => Owner::Shared,
            world => world,
        }
    }

    /// A playing client reads every world's groups but may change only a WorldModel's that is outside the DataModel. Returns
    /// whether it found the WorldModel outside it (a client's change, which looked: its parts are in no world), so
    /// [`Groups::changed`] does not look again.
    #[doc(hidden)]
    pub fn server_only(&self, engine: &Engine, world: Owner) -> Result<bool, Flow> {
        if engine.options.run_context != RunContext::Client || engine.options.edit_mode() {
            return Ok(false);
        }
        let inside = match world {
            Owner::Shared => true,
            Owner::Model(model) => engine.world.get().is_some_and(|data_model| self.model_inside(&engine.state.borrow(), data_model, model)),
        };
        if inside { raise("This API can only be used on the server!") } else { Ok(true) }
    }

    #[doc(hidden)]
    pub fn snapshot(&self) -> Snapshot {
        self.registry.borrow().snapshot()
    }

    /// A change a loopback client hears of: the first since the frame's last flush logs a marker, in its place among the
    /// frame's changes, and the flush sends the registry as it is then (loopback/replicate.rs flush, [`flushed`]), as a
    /// property's changes in a frame go out once with its last value. A frame that changes the groups many times sends one
    /// snapshot, and its client takes the parts' ids in once.
    #[doc(hidden)]
    pub fn replicate(&self, engine: &Engine) {
        let mut state = engine.state.borrow_mut();
        let Some(log) = state.loopback_log.as_mut() else { return };
        if !self.registry.borrow().is_default() {
            self.touched.set(true);
        }
        if !self.queued.replace(true) {
            log.push(crate::loopback::replicate::Change::CollisionGroups);
        }
    }

    /// A loopback server's WorldModel whose groups changed: the first change since the frame's last flush logs a marker, in its
    /// place among the frame's changes, and the flush sends its groups as they are then ([`flushed_model`]), once however often
    /// they changed, noting whether a change left them other than Default alone, as [`Groups::replicate`] does for the
    /// DataModel's. A WorldModel with no groups of its own has nothing to send.
    #[doc(hidden)]
    pub fn queue_model(&self, engine: &Engine, model: InstanceId) {
        let mut state = engine.state.borrow_mut();
        let Some(log) = state.loopback_log.as_mut() else { return };
        let Some(touched) = self.models.borrow().get(&model).map(|registry| !registry.is_default()) else { return };
        let mut unsent = self.unsent.borrow_mut();
        if let Some(held) = unsent.get_mut(&model) {
            *held |= touched;
        } else {
            unsent.insert(model, touched);
            self.logged.set(self.logged.get() + 1);
            log.push(crate::loopback::replicate::Change::WorldGroups(model));
        }
    }

    #[doc(hidden)]
    pub fn is_part(&self, reflection: &Reflection, state: &State, id: InstanceId) -> bool {
        reflection.class(state.dom.at(id).class).is_a(self.base_part)
    }

    /// Whether `node` is in the DataModel: up the tree to it.
    #[doc(hidden)]
    pub fn inside(state: &State, data_model: crate::World, node: Option<InstanceId>) -> bool {
        node.is_some_and(|node| node == data_model.game || state.dom.is_descendant_of(node, data_model.game))
    }

    /// Whether the WorldModel `model` is in the DataModel, and how many of its ancestors that looked at: one in the Workspace is
    /// found from the homes the dom keeps (dom.rs Dom::is_descendant_of_home) and looks at none; another is looked for up the
    /// tree, a parent at a time.
    fn model_inside_walked(&self, state: &State, data_model: crate::World, model: InstanceId) -> (bool, usize) {
        if state.dom.is_descendant_of_home(model, data_model.workspace) {
            return (true, 0);
        }
        state.dom.is_descendant_of_steps(model, data_model.game)
    }

    /// [`Groups::model_inside_walked`]'s answer for a method call, a part's CollisionGroup write or a change of
    /// UseWorkspaceCollisionGroups, which pay for the ancestors it looked at as IsDescendantOf does (cost.rs ANCESTOR_STEP:
    /// lua::instance::descendant_of), on the state the caller holds. A Parent write's hook does not: the move paid for the
    /// ancestor chains of the old parent and the new one (cost.rs reparent_chains), and a WorldModel above either is in its
    /// chain.
    #[doc(hidden)]
    pub fn model_inside(&self, state: &State, data_model: crate::World, model: InstanceId) -> bool {
        let (inside, steps) = self.model_inside_walked(state, data_model, model);
        charge_on(state, steps as f64 * crate::cost::ANCESTOR_STEP);
        inside
    }

    /// The world of what is under `node` (a part's parent): the nearest WorldRoot at or above it, found from the homes the dom
    /// keeps (dom.rs Dom::home_step: one step a WorldRoot above it, however deep it is). The Workspace, or a WorldModel while it
    /// is in the DataModel; None elsewhere. `paid`: whether the caller paid for the walk up a WorldModel's chain already (a
    /// Parent write's hook), else it is charged here ([`Groups::model_inside`]).
    #[doc(hidden)]
    pub fn world_at(&self, state: &State, reflection: &Reflection, data_model: crate::World, node: Option<InstanceId>, paid: bool) -> Option<Owner> {
        let mut at = node;
        while let Some(id) = at {
            if id == data_model.workspace {
                return Some(Owner::Shared);
            }
            let class = reflection.class(state.dom.at(id).class);
            if class.is_a(self.world_model) {
                let inside = if paid { self.model_inside_walked(state, data_model, id).0 } else { self.model_inside(state, data_model, id) };
                return inside.then_some(Owner::Model(id));
            }
            if class.is_a(self.world_root) {
                return None;
            }
            at = state.dom.home_step(id);
        }
        None
    }

    /// The parts whose nearest world is the WorldModel `root`'s: its descendants but those in a WorldModel below it, in
    /// GetDescendants' order, and how many other instances the walk looked at (no index is read for them: the module's
    /// notes).
    #[doc(hidden)]
    pub fn parts_of(&self, state: &State, reflection: &Reflection, root: InstanceId) -> (Vec<InstanceId>, usize) {
        let mut parts = Vec::new();
        let mut walked = 0;
        let mut stack: Vec<InstanceId> = state.dom.at(root).children.iter().rev().copied().collect();
        while let Some(node) = stack.pop() {
            let instance = state.dom.at(node);
            let class = reflection.class(instance.class);
            if class.is_a(self.base_part) {
                parts.push(node);
            } else {
                walked += 1;
                if class.is_a(self.world_model) {
                    continue;
                }
            }
            stack.extend(instance.children.iter().rev().copied());
        }
        (parts, walked)
    }

    /// The id of the group the part's CollisionGroup names in `registry`, -1 for a name that is not registered, as
    /// CollisionGroupId holds it.
    #[doc(hidden)]
    pub fn group_id_of(&self, state: &State, registry: &Registry, part: InstanceId) -> Value {
        let id = state.dom.raw_get(part, self.group).and_then(Value::as_str).and_then(|name| registry.id(name.as_bytes()));
        Value::Number(id.map_or(-1.0, |id| id as f64))
    }
}

/// Charges the work clock `seconds` on the state the caller holds, as [`Resolved::charge_in`] does.
#[doc(hidden)]
pub fn charge_on(state: &State, seconds: f64) {
    if seconds > 0.0 {
        state.sched.charge(seconds);
        crate::boundary::add_cost(seconds);
    }
}

/// What a spatial query of the WorldRoot `root` reads of the group `name` its params give (world/query.rs Filter): which groups
/// it collides with, as bits by id, in the registry the parts of that world take their ids from (a WorldModel's own while it uses
/// them, else the DataModel's); None when it collides with every group: a name that is not registered there (measured, Studio
/// 0.747, a server and a loopback client alike: tools/parity/probes/query_collision_groups.luau), or a run that never touched
/// collision groups (Default alone, colliding with itself).
/// Also whether the name is a registered group other than Default (a query with such params costs a client more: cost.rs
/// QUERY_PARAMS_GROUP), and the parts' CollisionGroupId (whose value is a part's group id).
#[doc(hidden)]
pub fn query_mask(engine: &Engine, root: InstanceId, name: &[u8]) -> (Option<(u32, NameId)>, bool) {
    let Some(groups) = engine.physics.get() else { return (None, false) };
    if !groups.tracking.get() {
        return (None, false);
    }
    let world = {
        let state = engine.state.borrow();
        let model = state.dom.get(root).is_some_and(|instance| engine.reflection.class(instance.class).is_a(groups.world_model));
        groups.used(&state, if model { Owner::Model(root) } else { Owner::Shared })
    };
    let id = groups.read(world, |registry| registry.id(name).map(|id| (id, registry.masks[id])));
    (id.map(|(_, mask)| mask).filter(|&mask| mask != u32::MAX).map(|mask| (mask, groups.group_id)), id.is_some_and(|(id, _)| id != 0))
}

#[doc(hidden)]
pub fn contact_masks(engine: &Engine, state: &State, root: InstanceId) -> [u32; in_kinds::MAX_GROUPS] {
    let Some(groups) = engine.physics.get() else { return [u32::MAX; in_kinds::MAX_GROUPS] };
    let world = if root == engine.world().workspace { Owner::Shared } else { Owner::Model(root) };
    groups.read(groups.used(state, world), |registry| registry.masks)
}
