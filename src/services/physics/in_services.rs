//! The `services::physics` operations compiled in `r-engine-engine`.

use super::*;
use crate::dispatch::instance as core;
use crate::dispatch::services::physics::in_physics::GroupsInPhysics as _;
use crate::dispatch::services::physics::in_world::GroupsInWorld as _;
use std::cell::Cell;

/// What a WorldModel with UseWorkspaceCollisionGroups true warns once, after its full name and ": " (Studio 0.748)
const OWN_GROUPS_UNUSED: &str = "UseWorkspaceCollisionGroups is true, so this WorldModel's own collision groups are not the ones used for its simulation. If you meant to access or change the simulated groups, set UseWorkspaceCollisionGroups to false or edit them on the Workspace.";

thread_local! {
    /// How many instances the group changes have looked at on this thread, each Terrain and each part they work out, and each
    /// other instance a WorldModel's walk looks at (tests)
    pub static LOOKED_AT: Cell<u64> = const { Cell::new(0) };
}

/// Counts instances a group change looked at ([`LOOKED_AT`], tests)
#[doc(hidden)]
pub fn looked_at(_count: usize) {
    if crate::dispatch::testing::on() {
        LOOKED_AT.with(|looked| looked.set(looked.get() + _count as u64));
    }
}

/// The parts a group change looked at, those whose CollisionGroupId it changed, and r-engine's own walks for them.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub struct Resolved {
    #[doc(hidden)]
    pub parts: usize,
    #[doc(hidden)]
    pub changed: usize,
    /// What the walks that put the changed parts in the Workspace's order cost past their allowance (broadphase.rs
    /// `order_cost`: r-engine's own work, for parts whose paths meet only far up), in seconds
    #[doc(hidden)]
    pub ordered: f64,
    /// The other instances a walk of a WorldModel's descendants looked at for its parts ([`Groups::parts_of`]: r-engine's own work,
    /// at a recursive find's price for a node, cost.rs FIND_NODE)
    #[doc(hidden)]
    pub walked: usize,
}

impl Resolved {
    /// What a server spends on them beyond the call (cost.rs COLLISION_GROUP_PART, COLLISION_GROUP_CHANGED), and r-engine's walks
    /// that order them and that find a WorldModel's parts.
    fn charge(self, engine: &Engine) {
        self.charge_in(&engine.state.borrow());
    }

    /// [`Resolved::charge`] where the state is borrowed already.
    #[doc(hidden)]
    pub fn charge_in(self, state: &State) {
        self.charge_at(state, crate::dispatch::cost::COLLISION_GROUP_PART, crate::dispatch::cost::COLLISION_GROUP_CHANGED);
    }

    /// What a client spends on them taking in a snapshot of its server's groups (cost.rs CLIENT_GROUP_PART, CLIENT_GROUP_CHANGED),
    /// and r-engine's walks.
    fn charge_client(self, engine: &Engine) {
        self.charge_at(&engine.state.borrow(), crate::dispatch::cost::CLIENT_GROUP_PART, crate::dispatch::cost::CLIENT_GROUP_CHANGED);
    }

    fn charge_at(self, state: &State, part: f64, changed: f64) {
        let parts = self.parts as f64 * part + self.changed as f64 * changed;
        charge_on(state, parts + self.ordered + self.walked as f64 * crate::dispatch::cost::FIND_NODE);
    }
}

/// Clone gives each WorldModel's copy the original's groups.
#[doc(hidden)]
pub fn cloned(engine: &Engine, pairs: &[(InstanceId, InstanceId)]) {
    let Some(groups) = engine.physics.get() else { return };
    let mut models = groups.models.borrow_mut();
    if models.is_empty() {
        return;
    }
    for &(original, copy) in pairs {
        if let Some(registry) = models.get(&original).cloned() {
            models.insert(copy, registry);
        }
    }
}

/// The WorldModels with groups of their own among `ids` (a tree a loopback server sends whole, or an instance it sends again
/// as it comes back into the replicated containers), each with its groups, by its place among `ids`: the client's copy takes
/// them before the tree enters, with the frame's changes to them ([`Snapshot::touched`]), so their marker sends nothing more.
/// Nothing is looked up while no WorldModel has groups.
#[doc(hidden)]
pub fn sent_models(engine: &Engine, ids: impl Iterator<Item = InstanceId>) -> Vec<(u32, Snapshot)> {
    let Some(groups) = engine.physics.get() else { return Vec::new() };
    let models = groups.models.borrow();
    if models.is_empty() {
        return Vec::new();
    }
    let mut unsent = groups.unsent.borrow_mut();
    ids.enumerate()
        .filter_map(|(index, id)| {
            let registry = models.get(&id)?;
            let touched = unsent.remove(&id).unwrap_or(false);
            Some((index as u32, Snapshot { touched, ..registry.snapshot() }))
        })
        .collect()
}

/// A loopback client's copy of a server WorldModel takes its groups (its parts their ids, under the rule the DataModel's
/// follow: [`Groups::apply`]).
#[doc(hidden)]
pub fn apply_model_snapshot(engine: &Engine, model: InstanceId, snapshot: Snapshot) {
    if let Some(groups) = engine.physics.get() {
        groups.apply(engine, Owner::Model(model), snapshot);
    }
}

/// Methods of `Groups` that need what only this crate and those above it have
#[doc(hidden)]
pub trait GroupsInServices: ::core::marker::Sized {
    /// A WorldModel's first call (past its casts) while UseWorkspaceCollisionGroups is true warns once, naming it by its full
    /// name at what a client spends building one (lua::instance::full_name).
    fn warn_unused(&self, engine: &Engine, world: Owner);
    /// A script's change of a world's groups (a server's, a client's of a WorldModel outside the DataModel, or in edit): when
    /// a group came, went or changed its name (`ids`), the parts that use them take their ids again, at what a server spends
    /// on that ([`Resolved::charge`]); a loopback client hears of it. `outside`: [`Groups::server_only`] found the WorldModel
    /// outside the DataModel, so there are no parts to work out and no walk up to look for it again.
    fn changed(&self, engine: &Engine, world: Owner, ids: bool, outside: bool);
    /// A loopback client takes the groups its server sent, the DataModel's or a WorldModel's copy's, at the join or once in a
    /// frame's changes. Groups other than Default alone, or a frame whose changes left them so ([`Snapshot::touched`]), start
    /// its parts' tracking. The parts that use them take their ids again, unless the parts were already followed and no
    /// group's name changed (a WorldModel's copy with no groups yet holds Default alone): a mask alone leaves the ids, as
    /// CollisionGroupSetCollidable leaves them on the server. One rule for both kinds of snapshot. A snapshot of the groups the
    /// client holds that leaves its tracking as it was (the join's Default alone from a server that never touched its groups)
    /// changes nothing and looks at no part. The parts it works out cost what a client spends on them (cost.rs CLIENT_GROUP_PART,
    /// CLIENT_GROUP_CHANGED), and a WorldModel's walk to them, r-engine's own work, what the server's change pays for it.
    fn apply(&self, engine: &Engine, world: Owner, snapshot: Snapshot);
    /// The parts of the world that uses `world`'s registry take their ids again: a group came, went or changed its name. The
    /// DataModel's reaches the Workspace's own parts ([`Groups::resolve_placed`]); a WorldModel's its parts while it is in the
    /// DataModel and uses its own groups ([`Groups::resolve_model`]).
    fn resolve_world(&self, engine: &Engine, world: Owner) -> Resolved;
    /// The parts of each WorldModel in the DataModel that uses the Workspace's groups (UseWorkspaceCollisionGroups true) take the
    /// DataModel's ids again, firing Changed where one changes: those the walk of its descendants finds ([`Groups::parts_of`]).
    fn resolve_borrowing(&self, engine: &Engine) -> Resolved;
    /// The Workspace's own parts take the DataModel's ids again. The parts are those the spatial queries' broadphase holds
    /// (world/query.rs `placed_parts`, brought up to the dom's changes), and the Terrain in the Workspace, which it leaves out:
    /// the Workspace's other instances are not looked at, as a server's change costs next to nothing more beside 100,000
    /// Folders (the module's notes). The broadphase holds the parts of the WorldModels in the Workspace too, whose world is
    /// their WorldModel's: each is looked at and left out (its home is not the Workspace). A part whose id stays stores it,
    /// firing nothing, in the broadphase's order; the parts whose ids change take theirs, firing Changed, in the order the
    /// Workspace's descendants are listed (broadphase.rs `sort_by_order`), the order a walk of the Workspace gave them. Returns
    /// how many parts it looked at, how many of their ids changed and what putting those in order costs.
    fn resolve_placed(&self, engine: &Engine) -> Resolved;
    /// The WorldModel `model`'s own parts take its ids again, while it is in the DataModel and uses its own groups: those the
    /// walk of its descendants finds ([`Groups::parts_of`]), in that order. Returns how many parts it looked at, how many of
    /// their ids changed and how many other instances the walk looked at.
    fn resolve_model(&self, engine: &Engine, model: InstanceId) -> Resolved;
}

impl GroupsInServices for Groups {
    fn warn_unused(&self, engine: &Engine, world: Owner) {
        let Owner::Model(model) = world else { return };
        if !self.uses_workspace(&engine.state.borrow(), model) || self.warned.borrow().contains(&model) {
            return;
        }
        let name = crate::dispatch::lua::instance::full_name(engine, model);
        self.warned.borrow_mut().insert(model);
        engine.warn(format!("{name}: {OWN_GROUPS_UNUSED}"));
    }

    fn changed(&self, engine: &Engine, world: Owner, ids: bool, outside: bool) {
        if engine.options.physics && world == Owner::Shared && let Some(scene) = &mut engine.state.borrow_mut().physics { scene.geometry_changed(); }
        if ids {
            self.tracking.set(true);
            if !outside {
                self.resolve_world(engine, world).charge(engine);
            }
        }
        match world {
            Owner::Shared => self.replicate(engine),
            Owner::Model(model) => self.queue_model(engine, model),
        }
    }

    fn apply(&self, engine: &Engine, world: Owner, snapshot: Snapshot) {
        let followed = self.tracking.get();
        let touched = snapshot.touched;
        let registry = Registry::from_snapshot(snapshot);
        let (held, renamed) = self.read(world, |held| (held.names == registry.names && held.masks == registry.masks, held.names != registry.names));
        let masks_changed = self.read(world, |held| (0..MAX_GROUPS).filter(|&id| held.masks[id] != registry.masks[id]).fold(0u32, |bits, id| bits | 1 << id));
        let masks_changed = (masks_changed != 0).then_some(masks_changed);
        let follows = followed || touched || !registry.is_default();
        if held && follows == followed {
            return;
        }
        if engine.options.physics && world == Owner::Shared && let Some(scene) = &mut engine.state.borrow_mut().physics { scene.geometry_changed(); }
        self.tracking.set(follows);
        match world {
            Owner::Shared => *self.registry.borrow_mut() = registry,
            Owner::Model(model) => {
                self.models.borrow_mut().insert(model, registry);
            }
        }
        if !followed || renamed {
            self.resolve_world(engine, world).charge_client(engine);
        } else if let (Owner::Shared, Some(changed)) = (world, masks_changed) {
            // (a snapshot that changed masks alone: the client works out its parts in those groups again, at what it spends on
            // them, cost.rs CLIENT_GROUP_MASK_PART; it changes no id)
            let (_, grouped) = self.parts_in(engine, changed);
            charge_on(&engine.state.borrow(), grouped as f64 * crate::dispatch::cost::CLIENT_GROUP_MASK_PART);
        }
    }

    fn resolve_world(&self, engine: &Engine, world: Owner) -> Resolved {
        match world {
            Owner::Shared => {
                let placed = self.resolve_placed(engine);
                let borrowing = self.resolve_borrowing(engine);
                Resolved { parts: placed.parts + borrowing.parts, changed: placed.changed + borrowing.changed, ordered: placed.ordered, walked: placed.walked + borrowing.walked }
            }
            Owner::Model(model) => self.resolve_model(engine, model),
        }
    }

    fn resolve_borrowing(&self, engine: &Engine) -> Resolved {
        let Some(data_model) = engine.world.get() else { return Resolved::default() };
        let reflection = &engine.reflection;
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        let models = state.dom.instances_of_class(self.world_model);
        let mut resolved = Resolved::default();
        for model in models {
            if !self.uses_workspace(&state, model) || !self.model_inside(&state, data_model, model) {
                continue;
            }
            let (parts, walked) = self.parts_of(&state, reflection, model);
            looked_at(parts.len() + walked);
            resolved.parts += parts.len();
            resolved.walked += walked;
            for part in parts {
                resolved.changed += usize::from(self.resolve(&mut state, reflection, &hooks, Owner::Shared, part, false));
            }
        }
        resolved
    }

    fn resolve_placed(&self, engine: &Engine) -> Resolved {
        let Some(data_model) = engine.world.get() else { return Resolved::default() };
        let mut parts = Vec::new();
        crate::dispatch::world::query::placed_parts(engine, &mut parts);
        let reflection = &engine.reflection;
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        looked_at(parts.len());
        if let Some(terrain) = self.terrain {
            let terrains = state.dom.instances_of_class(terrain);
            looked_at(terrains.len());
            parts.extend(terrains.into_iter().filter(|&id| state.dom.is_descendant_of_home(id, data_model.workspace)));
        }
        let registry = self.registry.borrow();
        let mut changes = Vec::new();
        for &part in &parts {
            if state.dom.home(part) != Some(data_model.workspace) {
                continue;
            }
            let id = self.group_id_of(&state, &registry, part);
            if state.dom.raw_get(part, self.group_id).is_some_and(|held| held.same(&id)) {
                core::raw_set(&mut state, reflection, &hooks, part, self.group_id, id);
            } else {
                changes.push((part, id));
            }
        }
        let steps = crate::dispatch::world::broadphase::sort_by_order(&state.dom, data_model.workspace, &mut changes, |(part, _)| *part);
        let mut resolved = Resolved { parts: parts.len(), ordered: crate::dispatch::world::broadphase::order_cost(steps, changes.len()), ..Resolved::default() };
        for (part, id) in changes {
            resolved.changed += usize::from(core::raw_set(&mut state, reflection, &hooks, part, self.group_id, id));
        }
        resolved
    }

    fn resolve_model(&self, engine: &Engine, model: InstanceId) -> Resolved {
        let Some(data_model) = engine.world.get() else { return Resolved::default() };
        let reflection = &engine.reflection;
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        if self.uses_workspace(&state, model) || !self.model_inside(&state, data_model, model) {
            return Resolved::default();
        }
        let (parts, walked) = self.parts_of(&state, reflection, model);
        looked_at(parts.len() + walked);
        let mut resolved = Resolved { parts: parts.len(), walked, ..Resolved::default() };
        for part in parts {
            resolved.changed += usize::from(self.resolve(&mut state, reflection, &hooks, Owner::Model(model), part, false));
        }
        resolved
    }
}
