//! Replication, server to client: the copy of the replicated containers at the join, then the server's changes there, one
//! frame's at a time, in the stream with its remote traffic. Measured in a play session's two sides (Studio 0.747,
//! tools/parity/probes/loopback; docs/engine.md, Log 2026-11-19):
//!
//! - What reaches the client: the children of [`CONTAINERS`] (ReplicatedFirst's only at the join), not ServerStorage's
//!   or ServerScriptService's; the harness's RInterfaceFixtures stays the server's, and so does, wherever it is and with all below
//!   it, an instance of a class Roblox tags NotReplicated (a Camera: [`stays_on_server`]; Studio 0.751).
//! - Of an instance: its class, Name, every property but those rbx-dom marks NotReplicated (LocalTransparencyModifier among
//!   them, measured), its attributes and tags; a property holding an instance the client lacks reads nil until that arrives ([`Unresolved`]), an attribute
//!   holding one as an InstanceHandle of none (Studio 0.748: [`attribute_ref`]); a server
//!   Script without its source (one whose RunContext is Client with it), a LocalScript or ModuleScript with it.
//! - When: a frame's changes go out when the frame ends, each as its value then, in the order first made: an instance made
//!   and written in the frame arrives whole, three writes to one property give one Changed with the last value, a write
//!   and its revert give none, two properties' Changed come in the order first written, and remote events keep their
//!   place among them (an instance made, parented and passed to FireClient arrives before the event). A write naming an
//!   instance that enters the containers later in the frame goes out right after it, so the client finds what it names (a
//!   Character set to a model before the model's parent: loopback_tests.rs).
//! - Hierarchy: an instance the server unparents or moves out of the containers keeps its copy on the client with Parent
//!   nil (it comes back as the same instance); one destroyed in the containers is destroyed there, with the copy of every
//!   instance below it, wherever the client has put that (one nothing holds is kept until the frame's flush sends that:
//!   [`Change::Moved`]'s `held`). A destroy out of the containers reaches no client, in the frame it left them or later: the
//!   client keeps its copy with Parent nil and what is in it (Studio 0.747: a client keeps what it took out of a delivery
//!   folder the server unparents and destroys, tools/parity/probes/loopback/replication_client_moved.luau). Every move
//!   arrives, in order, however
//!   many one frame made (Studio 0.747, tools/parity/probes/loopback/replication_same_frame_moves.luau): out of a parent
//!   and back, through another folder, out of the containers and back are each two moves; a new instance arrives at the
//!   parent it first had in the containers, then moves; a move then a destroy arrive in that order. A move made while the
//!   instance is out of the containers never arrives. An instance coming back into the containers, in the same frame or
//!   later, enters as a client takes a tree it knows: its copy's children leave it, it enters, then each of its children
//!   enters so in turn, a new one arriving in its place (replication_reentry_tree.luau; [`re_enter`]).
//! - Order: each side keeps its lists as a client does (dom.rs Children: out of a list of more than 20 the last child takes a
//!   taken one's place), so the server's changes leave the client's lists in the server's order; but the join's copy lists
//!   each list in the order its children came into the containers ([`Ranks`]: tools/parity/probes/loopback/child_order.luau), a
//!   later client's Players the players before its own the last first ([`push_players`]), and lists built at those joins
//!   the latest batch first ([`push_joined`]).
//!
//! The client applies them at its receive point through the engine's setters, so its events fire, deferred, as for a
//! script's change; a physics move arrives without Changed. Of what the client does, only its own tools' moves and grips
//! (services/tools.rs) and a VehicleSeat's inputs (world/ownership.rs) reach the server, and the server sends them to its other
//! clients only.

use std::rc::Rc;

#[doc(hidden)]
pub use r_engine_engine::loopback::replicate::streaming;

use crate::luau::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{Endpoint, Side, bridge::{Bridge, Msg, Node}};
use crate::session::{
    ClassId, Engine, InstanceId, K, NameId, Reflection, State, dom::flags, instance as core, value::{Str, Value},
};

#[doc(hidden)]
pub use r_engine_kinds::loopback::replicate::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::loopback::replicate::in_engine;
#[doc(hidden)]
pub use r_engine_engine::members::loopback::replicate::in_anim;
#[doc(hidden)]
pub use r_engine_engine::dispatch::loopback::replicate::in_services;
#[doc(hidden)]
pub use crate::input::loopback::replicate::in_guiserv;
#[doc(hidden)]
pub use r_engine_lualib::loopback::replicate::in_lualib;
#[doc(hidden)]
pub use r_engine_motion::loopback::replicate::in_motion;
pub use in_kinds::{Hidden, To, Unresolved};
use in_kinds::{Told, Way};
#[doc(hidden)]
pub use in_kinds::stays_on_server;
pub(crate) use in_engine::{HiddenTable, Views, mark};
use in_engine::attributes_of;
pub use in_engine::{Change, Filter, Held, Log, Ranks, Withheld};
pub(crate) use in_services::take_import;
use in_services::{
    RefLists, attribute_ref, copy_values, fill_copy, flag_sent, node_of, replicated_props,
    resolve, set_attribute_ref, store_ref, take_deferred, write_prop,
};
#[cfg(feature = "bundles")]
use in_services::mirror_waiting;
pub use in_services::{property_replicates, replicates_in_a_world};
pub use in_lualib::{CONTAINERS, replication};

/// A value the server sent as the client takes it, and the instance it names that the client lacks
fn received(client: &Engine, endpoint: &Endpoint, value: Value) -> (Value, Option<InstanceId>) {
    match value {
        Value::Instance(target) => match super::lazy::to_client(client, endpoint, target) {
            Some(copy) => (Value::Instance(copy), None),
            None => (Value::Nil, Some(target)),
        },
        other => (other, None),
    }
}

/// Whether `at` is one of the replicated containers or inside one (`classes`: theirs), with nothing withheld above it
fn in_containers(state: &State, reflection: &Reflection, game: InstanceId, classes: &[ClassId], withheld: &Withheld, mut at: Option<InstanceId>) -> bool {
    while let Some(node) = at {
        let Some(instance) = state.dom.get(node) else { return false };
        if withheld.holds(state, reflection, node) {
            return false;
        }
        if instance.parent == Some(game) {
            return classes.contains(&instance.class);
        }
        at = instance.parent;
    }
    false
}

/// Starts the server's [`Ranks`] (a loopback pair's link): what the containers hold now is ranked in the server's order, and a
/// hook ranks each instance that comes into them until the last join's copy.
pub fn install_ranks(server: &Rc<Engine>, bridge: &Rc<Bridge>) {
    let game = server.world().game;
    let classes: Vec<ClassId> = CONTAINERS.iter().filter_map(|&name| server.reflection.class_id(name)).collect();
    let withheld = Withheld::new(server);
    {
        let state = server.state.borrow();
        let mut ranks = bridge.ranks.borrow_mut();
        ranks.on = true;
        for (_, service) in containers(server) {
            for &child in state.dom.at(service).children.iter().filter(|&&child| !withheld.holds(&state, &server.reflection, child)) {
                ranks.rank_tree(&state, child);
            }
        }
        ranks.start_setup();
    }
    let mut hooks = server.hooks.borrow_mut();
    let ranks = bridge.clone();
    let reflection = server.reflection.clone();
    hooks.hierarchy_changed.push(Box::new(move |state, id, old, new| {
        let mut ranks = ranks.ranks.borrow_mut();
        let inside = |at| in_containers(state, &reflection, game, &classes, &withheld, at);
        if ranks.on && new.is_some() && inside(new) && !inside(old) {
            ranks.rank_tree(state, id);
        }
    }));
    let ranks = bridge.clone();
    hooks.instance_freed.push(Box::new(move |_, id| {
        if let Some(rank) = ranks.ranks.borrow_mut().by_slot.get_mut(id.index as usize) {
            *rank = 0;
        }
    }));
}

/// Pushes `node`'s children onto the join's copy `stack` (each with `copy`, its client copy), so they pop in the order the copy
/// lists them in: by rank ([`Ranks`]), a child with none right after the child before it in the server's list. `keyed` is
/// scratch.
fn push_joined<P: Copy>(state: &State, ranks: &Ranks, node: InstanceId, copy: P, keyed: &mut Vec<(u64, InstanceId)>, stack: &mut Vec<(InstanceId, P)>) {
    rank_children(state, ranks, node, keyed);
    ranks.order_admissions(node, keyed);
    stack.extend(keyed.iter().rev().map(|&(_, child)| (child, copy)));
}

/// The Players of the join's copy into the client whose player is `own` ([`push_joined`]'s order but one): the players that came in
/// before its own are listed with the last of them first, then the others in the order they came (measured, Studio 0.747, sessions
/// of four real clients joined one after another, two takes alike: clients 2 to 4 listed 2,1 / 3,2,1 / 4,3,1,2, their own first and
/// a later player after them; tools/parity/probes/loopback/clients_order.luau, clients_join_lists.luau. Measured up to three players
/// before a client. For lists made at those joins see [`push_joined`].)
#[allow(clippy::too_many_arguments)]
fn push_players<P: Copy>(state: &State, ranks: &Ranks, players: InstanceId, copy: P, own: InstanceId, keyed: &mut Vec<(u64, InstanceId)>, stack: &mut Vec<(InstanceId, P)>) {
    rank_children(state, ranks, players, keyed);
    if let Some(at) = keyed.iter().position(|&(_, child)| child == own).filter(|&at| at > 1) {
        keyed[..at].rotate_right(1);
    }
    stack.extend(keyed.iter().rev().map(|&(_, child)| (child, copy)));
}

/// `node`'s children in `keyed` (cleared first) as the join's copy lists them ([`push_joined`])
fn rank_children(state: &State, ranks: &Ranks, node: InstanceId, keyed: &mut Vec<(u64, InstanceId)>) {
    keyed.clear();
    let (mut key, mut sorted) = (0, true);
    for &child in &state.dom.at(node).children {
        let rank = ranks.of(child);
        if rank != 0 {
            sorted &= rank > key;
            key = rank;
        }
        keyed.push((key, child));
    }
    if !sorted {
        crate::session::sort::by_key(keyed, |&(key, _)| key);
    }
}

/// The services of `engine` that replicate, by name, as they are now (found, not made)
fn containers(engine: &Engine) -> Vec<(&'static str, InstanceId)> {
    let game = engine.world().game;
    CONTAINERS.iter().filter_map(|&name| crate::session::services::find_service(engine, game, name).map(|id| (name, id))).collect()
}

/// [`containers`] at a client's join, every one of them: both sides hold them from the start (services/starting.rs), so one that no
/// script has asked for yet is made now, silently. The join pairs a client's with the server's once: one made after it had no pair, and
/// what the server put in it, and a message over it either way (a prompt's answer over MarketplaceService), was lost.
fn joined_containers(server: &Engine) -> Vec<(&'static str, InstanceId)> {
    CONTAINERS.iter().filter_map(|&name| crate::session::services::starting::held(server, name).map(|id| (name, id))).collect()
}

/// A joining client's own of the container `name`
fn container_copy(client: &Engine, name: &str) -> Result<InstanceId, String> {
    crate::session::services::starting::held(client, name).ok_or_else(|| format!("the client cannot make {name}"))
}

/// Makes what waits below `root` that only the server can make and the join is to copy: a lazily imported plan's levels
/// not made yet (a level made later is made without the engine's hooks, so nothing would send it). A manifest bundle that
/// waits to import stays waiting (project.rs `bundle_waits`: the join copies its placeholder, and the server imports it when
/// either side looks: lazy.rs), but in a world (the Workspace, a WorldModel), whose walks and recorder read it whole with
/// no script looking, it is imported now with all below it, as before; the Studio snapshot's placeholders stay lazy (each
/// side makes its own) outside those.
fn make_lazy_regions(server: &Engine, root: InstanceId, withheld: &Withheld) {
    let mut in_worlds = Vec::new();
    {
        let mut state = server.state.borrow_mut();
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            if withheld.own.contains(&node) {
                continue;
            }
            if crate::session::project::bundle_waits(&state, node) && state.dom.home(node).is_some() {
                in_worlds.push(node);
                continue;
            }
            if state.dom.at(node).has(flags::LAZY_PENDING) {
                crate::session::project::materialize_lazy(&mut state, &server.reflection, node);
            }
            state.dom.at(node).children.copy_to(&mut stack);
        }
    }
    for node in in_worlds {
        if server.state.borrow().dom.get(node).is_some() {
            crate::session::project::materialize_deep(server, node);
        }
    }
}

/// A client joining ([`join`]): its engine, its bridge, its player on the server and its own local player
pub struct Joining<'a> {
    pub client: &'a Rc<Engine>,
    /// The client's bridge
    pub bridge: &'a Rc<Bridge>,
    /// The server's side of it: `bridge`, or the server's own of a split pair ([`Bridge::split`])
    pub server_bridge: &'a Rc<Bridge>,
    pub server_player: InstanceId,
    pub client_player: InstanceId,
}

/// The join's copy of the server's replicated containers into each joining client (a session of several clients joins them
/// all at once, in roster order), and the hooks that log the server's changes from then on. The server's lazily made regions
/// are made first (the copy is of instances). Each client's player pairs with its local player, and the containers a server
/// makes for it (Backpack, PlayerGui, StarterGear) with the client's of their class, made where the client has none. Another
/// player's PlayerGui is not copied: a client never has one (measured, a 0.747 session of two clients,
/// tools/parity/probes/loopback/clients_private.luau: each client saw the other's Player with its Backpack and StarterGear and
/// what was in them, and no PlayerGui), a lone client's of the players a harness let in with no client of their own neither.
/// No event fires for the copy: no client script runs yet.
pub fn join(server: &Rc<Engine>, joining: &[Joining]) -> Result<(), String> {
    let filter = Rc::new(Filter::of_server(server));
    for joiner in joining {
        // (what both sides hold from the start and the server sends, as it has it now: services/starting.rs)
        crate::session::services::starting::share(server, joiner.client);
    }
    let services = joined_containers(server);
    for &(_, service) in &services {
        // (what only the server can make, made now: a lazily imported plan's instances; a bundle that waits to import stays
        // waiting, and the Studio snapshot's placeholders stay lazy: lazy.rs)
        crate::session::timing::time("loopback: join: make the server's lazy regions", || make_lazy_regions(server, service, &filter.withheld));
    }
    // each client's services, made where it has none (with no state borrowed: services run code as they are made)
    let mut pairs_of = Vec::with_capacity(joining.len());
    for joiner in joining {
        let mut pairs = Vec::with_capacity(services.len());
        for &(name, service) in &services {
            let copy = container_copy(joiner.client, name)?;
            pairs.push((name, service, copy));
        }
        pairs_of.push(pairs);
    }
    // (what each client's services hold before the copy: a client booting the place's own scripts shows its ReplicatedFirst
    // scripts that until its load, [`stage`])
    for (joiner, pairs) in joining.iter().zip(&pairs_of) {
        let state = joiner.client.state.borrow();
        let held = pairs.iter().filter(|&&(name, _, _)| name != "ReplicatedFirst").map(|&(_, _, copy)| Held::of(&state, copy)).collect();
        *joiner.bridge.before_join.borrow_mut() = held;
    }
    let copying = crate::session::timing::start("loopback: join: copy");
    let order = &joining[0].server_bridge.ranks;
    let mut ranks = std::mem::take(&mut *order.borrow_mut());
    // (the players' PlayerGuis: each client is sent its own alone)
    let guis = player_guis(server);
    let server_end = server.loopback();
    for (joiner, pairs) in joining.iter().zip(&pairs_of) {
        let private = hidden_at_join(server, &filter, joiner.server_bridge, &guis, joiner.server_player);
        copy_into(server, server_end.as_deref(), joiner, pairs, &ranks, &filter, &private);
    }
    if server_end.as_ref().is_some_and(|end| end.links.borrow().len() > joining.len()) {
        ranks.finish_setup(joining[0].server_player);
        ranks.after_join(true);
        *order.borrow_mut() = ranks;
    }
    // (a place file's LightingStyle and PrioritizeLightingQuality, which a client takes from its Technology where the file has no
    // migration marker: project.rs migrate_place_lighting; Compatibility's effects come over with the server's Lighting, so no
    // second pair)
    let migrated = server.state.borrow().project.migrated_lighting.for_client();
    if migrated != Default::default() {
        for (pairs, joiner) in pairs_of.iter().zip(joining) {
            if let Some(&(_, _, copy)) = pairs.iter().find(|&&(name, _, _)| name == "Lighting") {
                crate::session::project::give_migrated_lighting(joiner.client, copy, migrated);
            }
        }
    }
    copying.stop();
    // the server's replicated instances from now on, and the hooks that log their changes (ReplicatedFirst replicates no
    // more after the join)
    {
        let mut state = server.state.borrow_mut();
        for &(name, service) in &services {
            if name == "ReplicatedFirst" {
                continue;
            }
            mark(&mut state, &server.reflection, service, true, &filter.withheld);
        }
    }
    let terrain = server.state.borrow().terrain.copy();
    for joiner in joining {
        let (client, bridge) = (joiner.client, joiner.bridge);
        // Copy the server's collision-group registry before client scripts run (tools/parity/probes/loopback/collision_groups.luau)
        if let Some(snapshot) = crate::session::services::physics::snapshot(server) {
            crate::session::services::physics::apply_snapshot(client, snapshot);
        }
        // and the Terrain's cells and slots
        if let Some(terrain) = &terrain {
            client.state.borrow_mut().terrain.receive(terrain);
        }
        // and the own groups of the WorldModels the join copied
        for (id, snapshot) in crate::session::services::physics::model_snapshots(server) {
            let copy = bridge.ids.borrow().to_client.get(id);
            if let Some(copy) = copy {
                crate::session::services::physics::apply_model_snapshot(client, copy, snapshot);
            }
        }
        // (the manifest's aliases, for the client's own requests at its copy of the mount: project::model_assets share_aliases)
        #[cfg(feature = "bundles")]
        crate::session::project::model_assets::share_aliases(server, client, &|id| bridge.ids.borrow().to_client.get(id));
    }
    start_log(server);
    // (a split pair's client reads the filter too, at its load: [`stage`])
    for joiner in joining.iter().filter(|joiner| !Rc::ptr_eq(joiner.bridge, joiner.server_bridge)) {
        *joiner.bridge.filter.borrow_mut() = Some(filter.clone());
    }
    let bridges: Vec<Rc<Bridge>> = joining.iter().map(|joiner| joiner.server_bridge.clone()).collect();
    install(server, &bridges, filter);
    for joiner in joining {
        install_client(joiner.client, joiner.bridge);
    }
    // the tracks the server's Animators play: each client's copy of an Animator plays them on from where they are (measured: a track
    // the server played before a client joined plays on that client at the server's time; animation/mod.rs carried)
    let tracks = {
        let state = server.state.borrow();
        crate::session::animation::carried(server, &state, |animator| state.dom.get(animator).is_some_and(|instance| instance.flags & flags::REPLICATED != 0))
    };
    for joiner in joining {
        for track in tracks.iter().filter(|track| track.except != Some(joiner.server_player)) {
            let copy = joiner.bridge.ids.borrow().to_client.get(track.animator);
            if let Some(copy) = copy {
                crate::session::animation::receive(joiner.client, copy, &track.asset, &track.op, None);
            }
        }
    }
    Ok(())
}

/// A roster's client that joins a session in progress (loopback/mod.rs `join_late`): the copy [`join`] gives a client, of the
/// server's replicated containers as they are now (its player, already in Players, paired with its local player), into a session
/// whose changes replicate already: the containers stay marked and the hooks stay, the client's bridge takes the session's filter
/// and its own forgetting of freed instances. The server keeps entry ranks until the last client has its copy. What
/// the session's hidden table held for the client's bit from before (a client that had not joined lacked nothing yet) goes first.
pub fn join_late(server: &Rc<Engine>, joiner: &Joining) -> Result<(), String> {
    let server_end = server.loopback().ok_or("not a loopback server")?;
    let filter = server_end.bridge.filter.borrow().clone().ok_or("the session has not joined")?;
    crate::session::services::starting::share(server, joiner.client);
    let services = joined_containers(server);
    for &(_, service) in &services {
        make_lazy_regions(server, service, &filter.withheld);
    }
    let mut pairs = Vec::with_capacity(services.len());
    for &(name, service) in &services {
        let copy = container_copy(joiner.client, name)?;
        pairs.push((name, service, copy));
    }
    {
        let state = joiner.client.state.borrow();
        let held = pairs.iter().filter(|&&(name, _, _)| name != "ReplicatedFirst").map(|&(_, _, copy)| Held::of(&state, copy)).collect();
        *joiner.bridge.before_join.borrow_mut() = held;
    }
    server_end.hidden.borrow_mut().forget_bit(joiner.bridge.bit.get());
    let guis = player_guis(server);
    let private = hidden_at_join(server, &filter, joiner.server_bridge, &guis, joiner.server_player);
    copy_into(server, Some(&server_end), joiner, &pairs, &server_end.bridge.ranks.borrow(), &filter, &private);
    let migrated = server.state.borrow().project.migrated_lighting.for_client();
    if migrated != Default::default()
        && let Some(&(_, _, copy)) = pairs.iter().find(|&&(name, _, _)| name == "Lighting")
    {
        crate::session::project::give_migrated_lighting(joiner.client, copy, migrated);
    }
    let (client, bridge) = (joiner.client, joiner.bridge);
    if let Some(snapshot) = crate::session::services::physics::snapshot(server) {
        crate::session::services::physics::apply_snapshot(client, snapshot);
    }
    // (the frame's changes were taken just before: the next ones it hears of are the first after this copy)
    let terrain = server.state.borrow().terrain.copy();
    if let Some(terrain) = terrain {
        client.state.borrow_mut().terrain.receive(&terrain);
    }
    for (id, snapshot) in crate::session::services::physics::model_snapshots(server) {
        let copy = bridge.ids.borrow().to_client.get(id);
        if let Some(copy) = copy {
            crate::session::services::physics::apply_model_snapshot(client, copy, snapshot);
        }
    }
    #[cfg(feature = "bundles")]
    crate::session::project::model_assets::share_aliases(server, client, &|id| bridge.ids.borrow().to_client.get(id));
    *bridge.filter.borrow_mut() = Some(filter);
    // (the session's hooks forget a freed instance on the bridges that joined with it: this one's too, from now on)
    let log = bridge.clone();
    server.hooks.borrow_mut().instance_freed.push(Box::new(move |_, id| log.ids.borrow_mut().forget_server(id)));
    install_client(client, bridge);
    let tracks = {
        let state = server.state.borrow();
        crate::session::animation::carried(server, &state, |animator| state.dom.get(animator).is_some_and(|instance| instance.flags & flags::REPLICATED != 0))
    };
    for track in tracks.iter().filter(|track| track.except != Some(joiner.server_player)) {
        let copy = bridge.ids.borrow().to_client.get(track.animator);
        if let Some(copy) = copy {
            crate::session::animation::receive(client, copy, &track.asset, &track.op, None);
        }
    }
    Ok(())
}

/// Tests: a split pair joins by [`join`]'s one-bridge copy instead of [`join_split`], to compare the two
#[doc(hidden)]
pub struct JoinByCopy(bool);

thread_local! {
    static JOIN_BY_COPY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// (tests) How many instances [`outside_with`] has looked at
    #[doc(hidden)]
    pub static LOOKED_ABOVE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl JoinByCopy {
    #[doc(hidden)]
    pub fn force(on: bool) -> JoinByCopy {
        JoinByCopy(JOIN_BY_COPY.with(|cell| cell.replace(on)))
    }
}

impl Drop for JoinByCopy {
    fn drop(&mut self) {
        JOIN_BY_COPY.with(|cell| cell.set(self.0));
    }
}

/// Whether a split pair joins by [`join`] (tests only)
pub(super) fn join_by_copy() -> bool {
    crate::session::testing::on() && JOIN_BY_COPY.with(std::cell::Cell::get)
}

/// A split pair's join ([`Bridge::split`]): [`join`] for its one client in two parts that each touch one side alone, the server's
/// read into a [`JoinCopy`] ([`read_join`]), then the client's copy made of it ([`make_join`]). The same copy, pairs and hooks as
/// [`join`] makes.
pub fn join_split(server: &Rc<Engine>, joiner: &Joining) -> Result<(), String> {
    let copy = read_join(server, joiner.server_bridge, joiner.server_player);
    make_join(joiner.client, joiner.bridge, joiner.client_player, copy)
}

/// What a split pair's join reads of its server ([`read_join`]) for its client to make its copy of ([`make_join`]): the server's
/// part of [`join`], each value as the server held it
pub struct JoinCopy {
    /// The server's Players, which the client's filter names as the server's does
    players: Option<InstanceId>,
    /// The server made the starting children both sides hold (services/starting.rs share): the client takes them too
    shared_starting: bool,
    studio: crate::session::project::StudioShare,
    /// The containers in the copy's order: name, the server's instance, its values, and what the copy makes or pairs below it
    containers: Vec<(&'static str, InstanceId, Node, Vec<Joined>)>,
    migrated: crate::session::project::MigratedLighting,
    groups: Option<crate::session::services::physics::Snapshot>,
    terrain: Option<Box<crate::session::world::terrain::Changes>>,
    model_groups: Vec<(InstanceId, crate::session::services::physics::Snapshot)>,
    /// The mount's root, the project's folder and its policy setting (project::model_assets share_aliases)
    #[cfg(feature = "bundles")]
    aliases: (Option<InstanceId>, std::path::PathBuf, Option<String>),
    /// The server's instances where bundles wait, with what waits there (mirror_waiting)
    #[cfg(feature = "bundles")]
    waiting: Vec<(InstanceId, Option<Vec<String>>)>,
    /// The tracks the server's replicated Animators play that the client's copies play on
    tracks: Vec<crate::session::animation::TrackMsg>,
}

/// The server's changes are logged from now on, the Terrain's too
fn start_log(server: &Engine) {
    let mut state = server.state.borrow_mut();
    state.loopback_log = Some(Log::default());
    state.joints.loose = Some(Default::default());
    state.terrain.replicate();
}

/// One of [`JoinCopy`]'s containers in its Send form: its name, the server's instance, its values, and each [`Joined`] below it
type SentContainer = (&'static str, InstanceId, super::sendable::SNode, Vec<(Option<u32>, Pairing, bool, super::sendable::SNode)>);

/// A [`JoinCopy`] in the form another thread can own (a server on a thread of its own, loopback/mod.rs join_threaded): its nodes and
/// tracks in their Send form (sendable.rs), made again on the client's thread
pub struct SentJoin {
    players: Option<InstanceId>,
    shared_starting: bool,
    studio: crate::session::project::StudioShare,
    containers: Vec<SentContainer>,
    migrated: crate::session::project::MigratedLighting,
    groups: Option<crate::session::services::physics::Snapshot>,
    terrain: Option<Box<crate::session::world::terrain::Changes>>,
    model_groups: Vec<(InstanceId, crate::session::services::physics::Snapshot)>,
    #[cfg(feature = "bundles")]
    aliases: (Option<InstanceId>, std::path::PathBuf, Option<String>),
    #[cfg(feature = "bundles")]
    waiting: Vec<(InstanceId, Option<Vec<String>>)>,
    tracks: Vec<super::sendable::STrack>,
}

const _: fn() = || {
    fn send<T: Send>() {}
    send::<SentJoin>();
};

impl JoinCopy {
    /// This copy in its Send form
    pub(super) fn sent(self) -> SentJoin {
        use super::sendable::{SNode, STrack};
        SentJoin {
            players: self.players,
            shared_starting: self.shared_starting,
            studio: self.studio,
            containers: self
                .containers
                .into_iter()
                .map(|(name, id, node, list)| (name, id, SNode::of(&node), list.into_iter().map(|joined| (joined.parent, joined.pairing, joined.starting, SNode::of(&joined.node))).collect()))
                .collect(),
            migrated: self.migrated,
            groups: self.groups,
            terrain: self.terrain,
            model_groups: self.model_groups,
            #[cfg(feature = "bundles")]
            aliases: self.aliases,
            #[cfg(feature = "bundles")]
            waiting: self.waiting,
            tracks: self.tracks.iter().map(STrack::of).collect(),
        }
    }
}

impl SentJoin {
    /// The copy again, on the client's thread (`state`: the client's, which the meshes are made in)
    pub(super) fn made(self, state: &State) -> JoinCopy {
        let mut making = super::sendable::Making::new(Some(state));
        JoinCopy {
            players: self.players,
            shared_starting: self.shared_starting,
            studio: self.studio,
            containers: self
                .containers
                .into_iter()
                .map(|(name, id, node, list)| {
                    let node = node.made(&mut making);
                    let list = list.into_iter().map(|(parent, pairing, starting, node)| Joined { parent, pairing, starting, node: node.made(&mut making) }).collect();
                    (name, id, node, list)
                })
                .collect(),
            migrated: self.migrated,
            groups: self.groups,
            terrain: self.terrain,
            model_groups: self.model_groups,
            #[cfg(feature = "bundles")]
            aliases: self.aliases,
            #[cfg(feature = "bundles")]
            waiting: self.waiting,
            tracks: self.tracks.iter().map(super::sendable::STrack::made).collect(),
        }
    }
}

/// One instance the join's copy makes or pairs below a container, in the order [`copy_into`] takes them
struct Joined {
    /// What it goes under: the container (None) or one before it in the list
    parent: Option<u32>,
    pairing: Pairing,
    /// One of what both sides hold from the start (its serial)
    starting: bool,
    node: Node,
}

/// Which of the client's own instances a joined instance pairs with ([`copy_into`])
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pairing {
    /// The client's player
    Player,
    /// One of the client's starting children under the copy's parent, of its class, not paired yet
    Starting,
    /// One of the client player's children of its class not paired yet
    UnderPlayer,
    /// None: the client makes it
    Made,
}

/// The server's part of a split pair's join ([`join_split`]), in [`join`]'s order: the filter, its starting children shared, its lazy
/// regions made, its containers read as [`copy_into`] walks them (flagged sent; another player's PlayerGui noted hidden), its
/// containers marked replicated, its groups, aliases and tracks read, and its hooks installed
pub(super) fn read_join(server: &Rc<Engine>, server_bridge: &Rc<Bridge>, server_player: InstanceId) -> JoinCopy {
    let reflection = &server.reflection;
    let filter = Rc::new(Filter::of_server(server));
    let players = filter.players;
    let shared_starting = crate::session::services::starting::share_server(server);
    let services = joined_containers(server);
    for &(_, service) in &services {
        crate::session::timing::time("loopback: join: make the server's lazy regions", || make_lazy_regions(server, service, &filter.withheld));
    }
    let ranks = std::mem::take(&mut *server_bridge.ranks.borrow_mut());
    let private = hidden_at_join(server, &filter, server_bridge, &player_guis(server), server_player);
    let server_end = server.loopback();
    let (studio, containers_read) = {
        let mut state = server.state.borrow_mut();
        let studio = crate::session::project::studio_share(&state);
        let mut containers_read = Vec::with_capacity(services.len());
        let mut keyed: Vec<(u64, InstanceId)> = Vec::new();
        let mut stack: Vec<(InstanceId, Option<u32>)> = Vec::new();
        for &(name, service) in &services {
            let node = joined_node(&state, reflection, &filter, service, true);
            state.dom.at_mut(service).flags |= flags::SENT;
            if name == "Players" {
                push_players(&state, &ranks, service, None, server_player, &mut keyed, &mut stack);
            } else {
                push_joined(&state, &ranks, service, None, &mut keyed, &mut stack);
            }
            let mut list: Vec<Joined> = Vec::new();
            while let Some((id, parent)) = stack.pop() {
                if filter.withheld.holds(&state, reflection, id) {
                    continue;
                }
                if private.contains(&id) {
                    if let Some(end) = &server_end {
                        end.hidden.borrow_mut().hide_tree(&state, id, server_bridge.bit.get(), Hidden::Lacks);
                    }
                    continue;
                }
                let instance = state.dom.at(id);
                let starting = instance.serial >= crate::session::dom::STARTING_SERIALS;
                let pairing = if id == server_player {
                    Pairing::Player
                } else if starting {
                    Pairing::Starting
                } else if instance.parent == Some(server_player) {
                    Pairing::UnderPlayer
                } else {
                    Pairing::Made
                };
                let node = joined_node(&state, reflection, &filter, id, pairing != Pairing::Made);
                state.dom.at_mut(id).flags |= flags::SENT;
                let at = list.len() as u32;
                list.push(Joined { parent, pairing, starting, node });
                push_joined(&state, &ranks, id, Some(at), &mut keyed, &mut stack);
            }
            containers_read.push((name, service, node, list));
        }
        (studio, containers_read)
    };
    #[cfg(feature = "bundles")]
    let waiting: Vec<(InstanceId, Option<Vec<String>>)> = {
        let state = server.state.borrow();
        let assets = &state.project.model_assets;
        assets.waiting().map(|original| (original, assets.waiting_keys(original).cloned())).collect()
    };
    let migrated = server.state.borrow().project.migrated_lighting.for_client();
    {
        let mut state = server.state.borrow_mut();
        for &(name, service) in &services {
            if name == "ReplicatedFirst" {
                continue;
            }
            mark(&mut state, &server.reflection, service, true, &filter.withheld);
        }
    }
    let groups = crate::session::services::physics::snapshot(server);
    let terrain = server.state.borrow().terrain.copy();
    let model_groups = crate::session::services::physics::model_snapshots(server);
    #[cfg(feature = "bundles")]
    let aliases = crate::session::project::model_assets::alias_source(server);
    start_log(server);
    install(server, std::slice::from_ref(server_bridge), filter);
    let tracks = {
        let state = server.state.borrow();
        crate::session::animation::carried(server, &state, |animator| state.dom.get(animator).is_some_and(|instance| instance.flags & flags::REPLICATED != 0))
    };
    let tracks = tracks.into_iter().filter(|track| track.except != Some(server_player)).collect();
    JoinCopy {
        players,
        shared_starting,
        studio,
        containers: containers_read,
        migrated,
        groups,
        terrain,
        model_groups,
        #[cfg(feature = "bundles")]
        aliases,
        #[cfg(feature = "bundles")]
        waiting,
        tracks,
    }
}

/// An instance's values as the join's copy takes them ([`copy_values`]): [`node_of`]'s, and the replicated properties one by one too
/// when a plan table holds them and the copy may pair with an instance the client has (`listed`), which takes them so
fn joined_node(state: &State, reflection: &Reflection, filter: &Filter, id: InstanceId, listed: bool) -> Node {
    let mut node = node_of(state, reflection, filter, id, None);
    if listed && node.plan_props.is_some() {
        node.props = replicated_props(state, reflection, filter, id);
    }
    node
}

/// The client's part of a split pair's join ([`join_split`]), in [`join`]'s order: its starting children, its containers, what they
/// held before, the copy made and paired as [`copy_into`] makes it, the lighting, groups and aliases, its filter and hook, and the
/// server's tracks played on
pub(super) fn make_join(client: &Rc<Engine>, bridge: &Rc<Bridge>, client_player: InstanceId, copy: JoinCopy) -> Result<(), String> {
    if copy.shared_starting {
        crate::session::services::starting::share_client(client);
    }
    let game = client.world().game;
    let names: Vec<&'static str> = copy.containers.iter().map(|(name, ..)| *name).collect();
    let mut pairs = Vec::with_capacity(copy.containers.len());
    for (name, _, _, _) in &copy.containers {
        pairs.push(container_copy(client, name)?);
    }
    {
        let state = client.state.borrow();
        let held = names.iter().zip(&pairs).filter(|(name, _)| **name != "ReplicatedFirst").map(|(_, &service)| Held::of(&state, service)).collect();
        *bridge.before_join.borrow_mut() = held;
    }
    let copying = crate::session::timing::start("loopback: join: copy");
    let reflection = &client.reflection;
    {
        let mut state = client.state.borrow_mut();
        crate::session::project::take_studio(&mut state, game, copy.studio);
        let mut ids = bridge.ids.borrow_mut();
        let images = client.gui.image_copies.borrow();
        let mut refs: Vec<(InstanceId, NameId, InstanceId)> = Vec::new();
        let mut attribute_refs: Vec<(InstanceId, Str, InstanceId)> = Vec::new();
        let mut created = 0u64;
        for ((_, service, node, list), &service_copy) in copy.containers.into_iter().zip(&pairs) {
            ids.pair(service, service_copy);
            fill_joined(&mut state, reflection, service_copy, node, false, (&mut refs, &mut attribute_refs));
            let mut made_list: Vec<InstanceId> = Vec::with_capacity(list.len());
            for joined in list {
                let parent = joined.parent.map_or(service_copy, |at| made_list[at as usize]);
                let class = joined.node.class;
                let paired = match joined.pairing {
                    Pairing::Player => Some(client_player),
                    Pairing::Starting => state.dom.at(parent).children.iter().copied().find(|&child| {
                        let held = state.dom.at(child);
                        held.class == class && held.serial >= crate::session::dom::STARTING_SERIALS && ids.to_server.get(child).is_none()
                    }),
                    Pairing::UnderPlayer => state.dom.at(client_player).children.iter().copied().find(|&child| state.dom.at(child).class == class && ids.to_server.get(child).is_none()),
                    Pairing::Made => None,
                };
                let made = match paired {
                    Some(existing) => existing,
                    None => {
                        let made = if joined.starting {
                            core::create_starting(&mut state, reflection, class)
                        } else {
                            created += 1;
                            core::create(&mut state, reflection, class)
                        };
                        state.dom.attach(made, parent);
                        made
                    }
                };
                let original = joined.node.id;
                ids.pair(original, made);
                fill_joined(&mut state, reflection, made, joined.node, paired.is_none(), (&mut refs, &mut attribute_refs));
                if let Some(images) = images.as_ref() {
                    images(&state, &[(original, made)]);
                }
                made_list.push(made);
            }
        }
        for (made, name, target) in refs {
            store_ref(&mut state, made, name, target, ids.to_client.get(target));
        }
        for (made, name, target) in attribute_refs {
            set_attribute_ref(&mut state, made, &name, ids.to_client.get(target));
        }
        #[cfg(feature = "bundles")]
        for (original, keys) in copy.waiting {
            if let Some(made) = ids.to_client.get(original)
                && state.dom.get(made).is_some()
            {
                state.project.model_assets.set_remote(made, keys);
            }
        }
        for &service_copy in &pairs {
            crate::session::styles::attached(&mut state, service_copy);
        }
        crate::session::world::sound::joined(&mut state);
        crate::session::services::audio::joined(&mut state);
        bridge.stats.borrow_mut().created += created;
    }
    if copy.migrated != Default::default()
        && let Some(&lighting) = names.iter().zip(&pairs).find(|(name, _)| **name == "Lighting").map(|(_, lighting)| lighting)
    {
        crate::session::project::give_migrated_lighting(client, lighting, copy.migrated);
    }
    copying.stop();
    if let Some(snapshot) = copy.groups {
        crate::session::services::physics::apply_snapshot(client, snapshot);
    }
    if let Some(terrain) = copy.terrain {
        client.state.borrow_mut().terrain.receive(&terrain);
    }
    for (id, snapshot) in copy.model_groups {
        let made = bridge.ids.borrow().to_client.get(id);
        if let Some(made) = made {
            crate::session::services::physics::apply_model_snapshot(client, made, snapshot);
        }
    }
    #[cfg(feature = "bundles")]
    {
        let (root, project, policy) = copy.aliases;
        let made = root.and_then(|root| bridge.ids.borrow().to_client.get(root));
        crate::session::project::model_assets::take_aliases(client, made, &project, policy);
    }
    let mut filter = Filter::new(reflection);
    filter.players = copy.players;
    *bridge.filter.borrow_mut() = Some(Rc::new(filter));
    install_client(client, bridge);
    for track in copy.tracks {
        let made = bridge.ids.borrow().to_client.get(track.animator);
        if let Some(made) = made {
            crate::session::animation::receive(client, made, &track.asset, &track.op, None);
        }
    }
    Ok(())
}

/// A copy's values from its node, as [`copy_values`] gives them from the server's instance (`fresh`: a copy made now, else one the
/// client had, whose values are written over one by one)
#[doc(hidden)]
pub fn fill_joined(state: &mut State, reflection: &Reflection, to: InstanceId, node: Node, fresh: bool, (refs, attribute_refs): RefLists<'_>) {
    let Node { props, plan_props, attributes, plan_attributes, tags, source, mesh, solid, json, studio, studio_flags, .. } = node;
    let shared = if fresh { plan_props } else { None };
    let mut own: Vec<(NameId, Value)> = Vec::new();
    if shared.is_none() {
        own.reserve(props.len());
        for (name, value) in props {
            if let Some(target) = value.as_instance() {
                refs.push((to, name, target));
                continue;
            }
            own.push((name, value));
        }
    }
    let attributes: crate::session::dom::Attributes = match plan_attributes {
        Some((table, at)) => crate::session::dom::Attributes::Plan(table, at),
        None if attributes.is_empty() => Default::default(),
        None => {
            for (name, value) in &attributes {
                if let Value::Instance(target) = value {
                    attribute_refs.push((to, name.clone(), *target));
                }
            }
            attributes.into()
        }
    };
    let target = state.dom.at_mut(to);
    target.set_studio_node(studio);
    target.flags |= studio_flags;
    if let Some((table, at)) = shared {
        target.set_props(crate::session::dom::Props::Plan(table, at));
    } else if fresh {
        target.set_props(crate::session::dom::Props::from(own));
    } else {
        for (name, value) in own {
            target.store(name, value);
        }
    }
    if !fresh || !attributes.is_empty() {
        target.set_attributes(attributes);
    }
    for tag in tags.iter() {
        if !target.cold().tags.contains(tag) {
            target.cold_mut().tags.push(tag.clone());
        }
    }
    if json {
        target.flags |= flags::JSON_MODULE;
    }
    if let Some(script) = source {
        target.cold_mut().script = Some(Box::new(script));
    }
    if solid.is_some() {
        target.set_unmodeled(solid);
    }
    if studio_flags & flags::BUNDLE_ROOT != 0 {
        state.dom.note_unready();
    }
    if !fresh {
        state.dom.note_written(to);
    }
    crate::session::derived::copied_file_mesh(state, reflection, to, &[K::MeshId, K::TextureId]);
    state.dom.refresh_name(reflection, to);
    if let Some(mesh) = mesh {
        crate::session::meshes_collision::receive(state, to, mesh);
    }
    for name in tags.iter() {
        crate::session::services::tag_added(state, to, name);
    }
}

/// The services whose part of the load a 0.747 client takes first, in this order (measured: [`stage`]); the other containers'
/// follow, in [`CONTAINERS`]' order
const ARRIVAL: [&str; 9] = ["Lighting", "SoundService", "StarterPack", "StarterGui", "StarterPlayer", "Workspace", "Players", "Teams", "ReplicatedStorage"];

/// What a client booting the place's own scripts takes in at its load, after its ReplicatedFirst scripts started ([`stage`])
pub struct Load {
    /// By service, in the order they arrive
    services: Vec<Arrival>,
    /// The local player's children that arrive after the DataModel's Loaded: StarterGear, then Backpack and any other
    after: Vec<InstanceId>,
    player: Option<InstanceId>,
}

/// A service's part of a [`Load`]: the values its server gives it that differ from what it held before the join, the server's
/// attributes when they differ, and the children that come into it, in their order
struct Arrival {
    service: InstanceId,
    values: Vec<(NameId, Value)>,
    attributes: Option<Vec<(Str, Value)>>,
    children: Vec<InstanceId>,
}

/// A joined loopback client booting the place's own scripts (loopback/mod.rs boot), before its ReplicatedFirst scripts start: the
/// join's copy is taken back to what a 0.747 client holds when they start, and the rest kept for its [`Load`] (None for a client
/// with nothing held: not a joined loopback client, or one staged already).
///
/// Measured in Roblox 0.747 (one server, a client in a process of its own, offline; a place `rojo build` made with values,
/// attributes and children in nine services, 40 and 20,000 parts, StreamingEnabled, Deferred and Immediate; two takes each, kit
/// parity-backlog/probe/boot-rf-tree): at the first ReplicatedFirst script's first line the Workspace holds its Camera only, and
/// the other containers nothing but ReplicatedFirst's own and Players' local player, which holds PlayerGui and PlayerScripts, both
/// empty. The services read the values a client starts with (Gravity 196.2, ClockTime 14, StarterPlayer.CameraMaxZoomDistance
/// 400) and have no attributes, while the local player's own values are the server's (CameraMaxZoomDistance 50, TeamColor,
/// Neutral); its Team is nil (Teams is empty) and GetTagged finds nothing. The rest comes at the load ([`load`]). The services'
/// part arrives in [`ARRIVAL`]'s order, each service's values before its children: Lighting, SoundService, StarterPack, StarterGui,
/// StarterPlayer, Workspace, Players, Teams, then ReplicatedStorage's (a session sent one Script of it first and its BaseParts,
/// the Workspace's included, after everything else: not followed, a service's children arrive in their order, each whole).
///
/// The copy's children are taken out of the tree with no events (nothing of the client ran yet: the join made them with none),
/// kept (pinned) until they enter, and its services' values and attributes put back as they were.
pub fn stage(engine: &Rc<Engine>) -> Option<Load> {
    let endpoint = engine.loopback()?;
    let bridge = &endpoint.bridge;
    if endpoint.side != Side::Client || !bridge.joined.get() {
        return None;
    }
    let held = std::mem::take(&mut *bridge.before_join.borrow_mut());
    if held.is_empty() {
        return None;
    }
    let filter = bridge.filter.borrow().clone()?;
    let reflection = &engine.reflection;
    let world = engine.world();
    let player = world.local_player;
    // (what a look makes is made now, so it is taken out with the rest and a look before the load makes nothing new: the
    // services' Studio-only children of a place's snapshot, its player's starting children with PlayerScripts, no second Backpack)
    for held in &held {
        crate::session::lua::instance::materialize(engine, held.service);
    }
    if let Some(player) = player {
        crate::session::services::starting::make(engine, player);
    }
    let kept = [reflection.class_id("PlayerGui"), reflection.class_id("PlayerScripts")];
    // (the Workspace's SignalBehavior is the server's from the start: the scripts' events run as it says, and no Changed comes)
    let signal_behavior = reflection.name_id("SignalBehavior");
    let rank = |name: &str| ARRIVAL.iter().position(|&n| n == name).unwrap_or_else(|| ARRIVAL.len() + CONTAINERS.iter().position(|&n| n == name).unwrap_or(CONTAINERS.len()));
    let mut services: Vec<(usize, Arrival)> = Vec::with_capacity(held.len());
    let mut after = Vec::new();
    {
        let mut state = engine.state.borrow_mut();
        for Held { service, props, attributes } in held {
            let Some(instance) = state.dom.get(service) else { continue };
            let class = instance.class;
            let mut props = props;
            if let Some(name) = signal_behavior
                && let Some(value) = instance.props().get(name)
            {
                match props.binary_search_by_key(&name, |&(n, _)| n) {
                    Ok(at) => props[at].1 = value.clone(),
                    Err(at) => props.insert(at, (name, value.clone())),
                }
            }
            let before = |name: NameId| props.binary_search_by_key(&name, |&(n, _)| n).ok().map(|at| &props[at].1);
            let values: Vec<(NameId, Value)> = instance
                .props()
                .iter()
                .filter(|&(name, value)| filter.replicates(reflection, class, name) && !before(name).is_some_and(|held| held.same(value)))
                .map(|(name, value)| (name, value.clone()))
                .collect();
            let now = attributes_of(instance);
            let differ = now.len() != attributes.len() || now.iter().zip(&attributes).any(|(a, b)| a.0 != b.0 || !a.1.same(&b.1));
            let children: Vec<InstanceId> = instance.children.iter().copied().filter(|&child| Some(child) != player && child != world.camera).collect();
            let order = rank(&reflection.class(class).name);
            let target = state.dom.at_mut(service);
            target.set_props(crate::session::dom::Props::from(props));
            if differ {
                target.set_attributes(attributes.into());
            }
            for &child in &children {
                state.dom.detach(child);
                state.dom.pin(child);
            }
            services.push((order, Arrival { service, values, attributes: differ.then_some(now), children }));
        }
        if let Some(player) = player {
            let mut others: Vec<InstanceId> = state.dom.at(player).children.iter().copied().filter(|&child| !kept.contains(&Some(state.dom.at(child).class))).collect();
            // (StarterGear first, then Backpack: measured)
            if let Some(gear) = reflection.class_id("StarterGear")
                && let Some(at) = others.iter().position(|&child| state.dom.at(child).class == gear)
            {
                let gear = others.remove(at);
                others.insert(0, gear);
            }
            for &child in &others {
                state.dom.detach(child);
                state.dom.pin(child);
            }
            after = others;
        }
    }
    services.sort_by_key(|&(order, _)| order);
    // (its Team as the empty Teams gives it: nil)
    if let Some(player) = player {
        crate::session::services::teams::settle_local_player(engine, player, true);
    }
    Some(Load { services: services.into_iter().map(|(_, arrival)| arrival).collect(), after, player })
}

/// A staged client's load ([`stage`]), right after its ReplicatedFirst scripts started, in the frame they start (measured, 7 of
/// 8 takes; one Immediate take took two frames): service by service, the values its server gives it (each one's Changed: a 0.747
/// client fired Lighting's ClockTime and TimeOfDay, StarterPlayer's CameraMaxZoomDistance, the Workspace's Gravity, WorldPivot,
/// StreamingEnabled and Terrain, Players' PreferredPlayers), its attributes (none fired AttributeChanged), then its children, each
/// entering as a tree the server sends after the join does (DescendantAdded, the tagged instances' added signals, ChildAdded; a
/// Team in Teams gives the local player its Team; WaitForChild resumes). As the server's: no work-clock price (the join's copy
/// had none), no script starts (the boot queues them), and a tool's move is not the client's own.
pub fn load(engine: &Rc<Engine>, load: &Load) {
    let Some(endpoint) = engine.loopback() else { return };
    let muted = crate::session::scheduler::Muted::raise(&engine.state.borrow().sched.muted);
    endpoint.bridge.receiving.set(true);
    let reflection = &engine.reflection;
    for arrival in &load.services {
        {
            let hooks = engine.hooks.borrow();
            let mut state = engine.state.borrow_mut();
            for (name, value) in &arrival.values {
                core::raw_set(&mut state, reflection, &hooks, arrival.service, *name, value.clone());
            }
            if let Some(attributes) = &arrival.attributes {
                state.dom.at_mut(arrival.service).set_attributes(attributes.clone().into());
                crate::session::styles::attribute_changed(&mut state, arrival.service);
            }
        }
        for &child in &arrival.children {
            enter(engine, child, arrival.service);
        }
    }
    endpoint.bridge.receiving.set(false);
    drop(muted);
}

/// A staged client's arrivals after its DataModel's Loaded fired ([`stage`]): its player's StarterGear, then its Backpack (measured:
/// each one's ChildAdded after Loaded's handlers, in that order)
pub fn load_after(engine: &Rc<Engine>, load: &Load) {
    let (Some(endpoint), Some(player)) = (engine.loopback(), load.player) else { return };
    let muted = crate::session::scheduler::Muted::raise(&engine.state.borrow().sched.muted);
    endpoint.bridge.receiving.set(true);
    for &child in &load.after {
        enter(engine, child, player);
    }
    endpoint.bridge.receiving.set(false);
    drop(muted);
}

/// One of a load's children entering its parent, as a tree the server sends does ([`apply`]'s Tree), past a class's Parent lock
/// (Terrain, StarterPlayer's script folders: the engine's own move)
fn enter(engine: &Rc<Engine>, child: InstanceId, parent: InstanceId) {
    #[cfg(feature = "bundles")]
    crate::session::project::model_assets::before_parent(engine, child, parent);
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    if state.dom.get(child).is_some() {
        state.dom.unpin(child);
        let _ = core::set_parent_unlocked(&mut state, &engine.reflection, &hooks, child, Some(parent));
    }
}

/// The other side's track change arriving ([`track_changed`]): the copy here of its Animator plays it (animation/mod.rs receive); on
/// the server, as from the player of `bridge`'s client
pub(super) fn track(engine: &Rc<Engine>, endpoint: &Rc<super::Endpoint>, bridge: &Bridge, message: &crate::session::animation::TrackMsg) {
    let (animator, from) = match endpoint.side {
        Side::Client => (super::lazy::to_client(engine, endpoint, message.animator), None),
        Side::Server => (bridge.ids.borrow().to_server.get(message.animator), bridge.player.get().map(|(player, _)| player)),
    };
    if let Some(animator) = animator {
        crate::session::animation::receive(engine, animator, &message.asset, &message.op, from);
    }
}

/// Each player's PlayerGui on the server: (the player, its PlayerGui)
fn player_guis(server: &Engine) -> Vec<(InstanceId, InstanceId)> {
    let reflection = &server.reflection;
    let (Some(player_class), Some(gui_class)) = (reflection.class_id("Player"), reflection.class_id("PlayerGui")) else { return Vec::new() };
    let Some(players) = crate::session::services::find_service(server, server.world().game, "Players") else { return Vec::new() };
    let state = server.state.borrow();
    let mut out = Vec::new();
    for &player in state.dom.at(players).children.iter() {
        if state.dom.at(player).class != player_class {
            continue;
        }
        if let Some(gui) = state.dom.find_child_of_class(player, gui_class) {
            out.push((player, gui));
        }
    }
    out
}

/// Both join paths use the same per-client view. SENT tracks enrollment in the server's change
/// log, while Hidden remembers which clients still need their first copy.
fn hidden_at_join(server: &Engine, filter: &Filter, bridge: &Bridge, guis: &[(InstanceId, InstanceId)], player: InstanceId) -> FxHashSet<InstanceId> {
    let mut hidden = FxHashSet::default();
    if let Some(stream) = &filter.streaming {
        let mut state = server.state.borrow_mut();
        let mut roots = Vec::new();
        stream.borrow_mut().update(&mut state, &server.reflection, &filter.withheld, bridge, &mut roots);
        hidden.extend(roots.iter().copied());
        flag_sent(&mut state, &server.reflection, &filter.withheld, roots, flags::SENT);
    }
    hidden.extend(guis.iter().filter(|&&(owner, _)| owner != player).map(|&(_, gui)| gui));
    hidden
}

/// The join's copy into one client ([`join`]). Each withheld instance is noted as one the client lacks ([`Hidden`]).
#[allow(clippy::too_many_arguments)]
fn copy_into(server: &Engine, server_end: Option<&Endpoint>, joiner: &Joining, pairs: &[(&'static str, InstanceId, InstanceId)], ranks: &Ranks, filter: &Filter, private: &FxHashSet<InstanceId>) {
    let (client, bridge, server_player, client_player) = (joiner.client, joiner.bridge, joiner.server_player, joiner.client_player);
    let mut server_state = server.state.borrow_mut();
    let mut client_state = client.state.borrow_mut();
    crate::session::project::share_studio(&server_state, &mut client_state, client.world().game);
    let reflection = &client.reflection;
    let mut ids = bridge.ids.borrow_mut();
    let images = client.gui.image_copies.borrow();
    let mut refs: Vec<(InstanceId, NameId, InstanceId)> = Vec::new();
    let mut attribute_refs: Vec<(InstanceId, Str, InstanceId)> = Vec::new();
    let mut created = 0u64;
    let mut keyed: Vec<(u64, InstanceId)> = Vec::new();
    let mut stack: Vec<(InstanceId, InstanceId)> = Vec::new();
    for &(name, service, copy) in pairs {
        ids.pair(service, copy);
        copy_values(&server_state, &mut client_state, reflection, filter, service, copy, false, (&mut refs, &mut attribute_refs), crate::session::services::tag_added);
        server_state.dom.at_mut(service).flags |= flags::SENT;
        if name == "Players" {
            push_players(&server_state, ranks, service, copy, server_player, &mut keyed, &mut stack);
        } else {
            push_joined(&server_state, ranks, service, copy, &mut keyed, &mut stack);
        }
        while let Some((node, parent)) = stack.pop() {
            if filter.withheld.holds(&server_state, reflection, node) {
                continue;
            }
            if private.contains(&node) {
                if let Some(end) = server_end {
                    end.hidden.borrow_mut().hide_tree(&server_state, node, bridge.bit.get(), Hidden::Lacks);
                }
                continue;
            }
            let instance = server_state.dom.at(node);
            let (class, parent_of_node) = (instance.class, instance.parent);
            // the loopback player is the client's local one; its containers the client's of their class
            let paired = if node == server_player {
                Some(client_player)
            } else if instance.serial >= crate::session::dom::STARTING_SERIALS {
                // (what the client made of its own before the join, of what both sides hold from the start)
                client_state.dom.at(parent).children.iter().copied().find(|&child| {
                    let held = client_state.dom.at(child);
                    held.class == class && held.serial >= crate::session::dom::STARTING_SERIALS && ids.to_server.get(child).is_none()
                })
            } else if parent_of_node == Some(server_player) {
                client_state.dom.at(client_player).children.iter().copied().find(|&child| client_state.dom.at(child).class == class && ids.to_server.get(child).is_none())
            } else {
                None
            };
            let made = match paired {
                Some(existing) => existing,
                None => {
                    let made = if instance.serial >= crate::session::dom::STARTING_SERIALS {
                        core::create_starting(&mut client_state, reflection, class)
                    } else {
                        created += 1;
                        core::create(&mut client_state, reflection, class)
                    };
                    client_state.dom.attach(made, parent);
                    made
                }
            };
            ids.pair(node, made);
            copy_values(&server_state, &mut client_state, reflection, filter, node, made, paired.is_none(), (&mut refs, &mut attribute_refs), crate::session::services::tag_added);
            // A join installs Image without a property write. As with make_join, register it after the copy.
            if let Some(images) = images.as_ref() {
                images(&client_state, &[(node, made)]);
            }
            server_state.dom.at_mut(node).flags |= flags::SENT;
            push_joined(&server_state, ranks, node, made, &mut keyed, &mut stack);
        }
    }
    // instance values, once every copy is made: the client's copy, or nil for one it lacks
    for (copy, name, target) in refs {
        store_ref(&mut client_state, copy, name, target, ids.to_client.get(target));
    }
    for (copy, name, target) in attribute_refs {
        set_attribute_ref(&mut client_state, copy, &name, ids.to_client.get(target));
    }
    // (the copies of the server's instances where bundles wait: the client's looks have the server import them)
    #[cfg(feature = "bundles")]
    {
        let waiting: Vec<InstanceId> = server_state.project.model_assets.waiting().collect();
        mirror_waiting(&server_state, &mut client_state, &ids, waiting.into_iter());
    }
    // (made in place with no hierarchy hook, tags and attributes too: the client's style pass takes the services' trees whole, its
    // next sound step the Playing Sounds)
    for &(_, _, copy) in pairs {
        crate::session::styles::attached(&mut client_state, copy);
    }
    crate::session::world::sound::joined(&mut client_state);
    crate::session::services::audio::joined(&mut client_state);
    bridge.stats.borrow_mut().created += created;
}

/// The server's hooks: a moved, written, attributed or tagged instance that replicates is logged for the frame's flush
/// ([`flush`]); each tests the instance's flag first, so a change elsewhere costs one test.
fn install(server: &Rc<Engine>, bridges: &[Rc<Bridge>], filter: Rc<Filter>) {
    crate::session::world::ownership::name_inputs(server);
    for bridge in bridges {
        *bridge.filter.borrow_mut() = Some(filter.clone());
    }
    // (what no class sends is not logged: an Animator's Transform writes, every joint of a rig a frame)
    let unsent = filter.names.clone();
    let mut hooks = server.hooks.borrow_mut();
    let (moving, reflection, workspace) = (filter.clone(), server.reflection.clone(), server.world().workspace);
    hooks.hierarchy_changed.push(Box::new(move |state, id, old, new| {
        let was = state.dom.at(id).flags & flags::REPLICATED != 0;
        let now = new.is_some_and(|parent| state.dom.at(parent).flags & flags::REPLICATED != 0) && !moving.withheld.holds(state, &reflection, id);
        if was != now {
            mark(state, &reflection, id, now, &moving.withheld);
        }
        // (into a server's Camera, say, or out of it)
        if was != now && !state.ownership.kept.is_empty() && (if now { old } else { new }).is_some_and(|parent| state.dom.is_descendant_of(parent, workspace)) {
            crate::world::joints::in_world::shown(state, &reflection, id);
        }
        let sent = state.dom.at(id).flags & flags::SENT != 0;
        // (a destroy in the containers takes the client's copy and the copies of what is below it, wherever the client has put
        // them; one out of them reaches no client, nor does an instance below a destroyed one on its own, which the destroy that
        // took it decided for: Studio 0.747, tools/parity/probes/loopback/replication_client_moved.luau)
        let gone = new.is_none() && state.dom.at(id).flags & flags::DESTROYED != 0;
        // (one of what stays on the server, destroyed where the client's view would hold it, takes the copies of what is in it all the
        // same; what is destroyed in it, or with it out of the containers, reaches no client: Studio 0.751,
        // tools/parity/probes/loopback/camera_moves.luau)
        let withheld = gone && !was && old.is_some_and(|parent| state.dom.get(parent).is_some_and(|parent| parent.flags & flags::REPLICATED != 0));
        if gone && !was && !withheld {
            return;
        }
        if (was || now || sent || withheld) && state.loopback_log.is_some() {
            // (a copy the client has, taken out of the tree: kept until the frame's flush has sent its move or its Destroy, which an
            // instance no script holds would otherwise be freed before, the client's copy left in place: a spawn's old Backpack)
            let held = sent && new.is_none();
            if held {
                state.dom.pin(id);
            }
            let by = state.collection.tools.moved_by(id);
            // (what is below a destroyed one that the client has copies of, in the server's order, the order their Destroy goes out
            // in; each held so until it is sealed)
            let below = if gone { state.dom.descendants_where(id, |instance| instance.flags & flags::SENT != 0) } else { Vec::new() };
            for &node in &below {
                state.dom.pin(node);
            }
            if let Some(log) = state.loopback_log.as_mut() {
                log.push(Change::Moved { id, parent: new, inside: now, was, held, gone, by });
                log.extend(below.into_iter().map(|node| Change::Moved { id: node, parent: None, inside: false, was: false, held: true, gone: true, by: None }));
            }
        }
    }));
    let physics_reflection = server.reflection.clone();
    hooks.property_changed.push(Box::new(move |state, id, name| {
        // (a styled value the style pass changed is no write: each side resolves its own, styles/resolve.rs; nor is a part placed
        // where its joints put it: each side places its assemblies from what replicates of them, world/joints.rs settle)
        if state.joints.placing() || state.styled_write || name == K::Parent as NameId || unsent.contains(&name) || state.dom.at(id).flags & flags::REPLICATED == 0 {
            return;
        }
        let quiet = state.quiet_write;
        crate::session::world::ownership::Ownership::server_write(state, &physics_reflection, id, name);
        if let Some(player) = state.ownership.from_player {
            state.ownership.owner_writes.insert((id, name), (Some(player), quiet));
        } else if !state.ownership.owner_writes.is_empty()
            && let Some(last) = state.ownership.owner_writes.get_mut(&(id, name)) {
            *last = (None, quiet);
        }
        if let Some(log) = state.loopback_log.as_mut() {
            log.prop(id, name, quiet);
        }
    }));
    hooks.attribute_changed.push(Box::new(move |state, id, name| {
        if state.dom.at(id).flags & flags::REPLICATED == 0 {
            return;
        }
        if let Some(log) = state.loopback_log.as_mut() {
            log.push(Change::Attr(id, Str::from(name)));
        }
    }));
    // (an import kept for a client copy on its way stays when the server frees the instance: the copy takes it when its tree
    // arrives, and its Destroy follows; apply)
    let logs = bridges.to_vec();
    // (a lone client's hidden table holds what is in the PlayerGuis of the players with no client: route)
    let server_end = server.loopback();
    hooks.instance_freed.push(Box::new(move |_, id| {
        if let Some(end) = &server_end {
            end.hidden.borrow_mut().remove(id);
        }
        for log in &logs {
            log.ids.borrow_mut().forget_server(id);
        }
    }));
}

/// The server hears what the client on `bridge` did to its own copy `sound` of `theirs` (world/sound/loopback.rs)
pub(super) fn client_sound(server: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Bridge, sound: InstanceId, theirs: Option<InstanceId>, act: super::bridge::SoundAct) {
    // (one of the place's snapshot below what the server has taken out has none there to play: lazy.rs write_arrives)
    let here = || (!bridge.ahead() || super::lazy::write_arrives(server, endpoint, sound)).then(|| super::remotes::in_motion::mapper(server, endpoint, bridge)(sound)).flatten();
    if let Some(sound) = theirs.or_else(here) {
        crate::session::world::sound::loopback::receive(server, bridge, sound, act);
    }
}

/// The client's hook: a copy it frees forgets its server instance
pub fn install_client(client: &Rc<Engine>, bridge: &Rc<Bridge>) {
    crate::session::world::ownership::watch_inputs(client);
    client.state.borrow_mut().sounds.teller = Some(crate::session::world::sound::Teller { pair: super::lazy::pair_own });
    let ids = bridge.clone();
    client.hooks.borrow_mut().instance_freed.push(Box::new(move |state, id| {
        ids.ids.borrow_mut().forget_client(id);
        state.unresolved.freed(id);
        state.ownership.unheard.remove(&id);
        #[cfg(feature = "bundles")]
        state.project.model_assets.set_remote(id, None);
    }));
}

/// The server's frame ended: its logged changes become messages, each read now, in the order first made, with its remote
/// messages in their places ([`Change`]); then the batch is sealed (bridge.rs).
pub fn flush(server: &Engine, bridge: &Bridge) {
    let _ = flush_and_seal(server, bridge);
}

/// [`flush`], returning whether a multi-client session already sealed every bridge (so the caller skips redundant server seals)
pub(super) fn flush_and_seal(server: &Engine, bridge: &Bridge) -> bool {
    let mut state = server.state.borrow_mut();
    // Requests expire in issue order. A stationary player can lose a focus even on an otherwise empty frame.
    let now = state.sched.heartbeat_count;
    if state.gravity.requested.first().is_some_and(|&(_, _, until)| until <= now) {
        state.gravity.requested.retain(|&(_, _, until)| until > now);
        if let Some(log) = state.loopback_log.as_mut() {
            log.push(Change::Focus);
        }
    }
    let loose = state.joints.loose.as_mut().map(crate::session::world::joints::unread::Loose::take).unwrap_or_default();
    let Some(mut log) = state.loopback_log.as_mut().filter(|log| !log.is_empty()).map(std::mem::take) else {
        if let Some(log) = state.loopback_log.as_mut() {
            log.extend(loose.into_iter().map(Change::Stands));
        }
        return false;
    };
    // (the copies held out of the tree for this flush let go once it is sealed, sent or not: see the hierarchy hook)
    let held: Vec<InstanceId> = if log.iter().any(|change| matches!(change, Change::Moved { held: true, .. })) {
        log.iter().filter_map(|change| match change {
            Change::Moved { id, held: true, .. } => Some(*id),
            _ => None,
        }).collect()
    } else {
        Vec::new()
    };
    let (routed, sealed) = flush_log(server, bridge, &mut state, &mut log);
    state.ownership.owner_writes.clear();
    for id in held {
        state.dom.unpin(id);
    }
    // Reuse the log's allocation across frames
    if let Some(slot) = state.loopback_log.as_mut()
        && slot.is_empty()
    {
        log.clear();
        *slot = log;
    }
    // (said a frame later: the client's handlers run first, with its part back where it stood)
    if let Some(log) = state.loopback_log.as_mut() {
        log.extend(loose.into_iter().map(Change::Stands));
    }
    if routed {
        return true;
    }
    let Some(out) = sealed else { return false };
    drop(state);
    let mut outgoing = bridge.outgoing(Side::Server).borrow_mut();
    if outgoing.open.is_empty() {
        outgoing.open = out;
    } else {
        outgoing.open.extend(out);
    }
    false
}

/// [`flush_and_seal`]'s work on the frame's `log` (drained): whether a session's messages were routed, else the messages for a lone
/// client (none when it hears nothing)
fn flush_log(server: &Engine, bridge: &Bridge, state: &mut State, log: &mut Log) -> (bool, Option<Vec<Msg>>) {
    // (the collision groups as they are now, if they changed since the last flush: sent in the place of the first change)
    let mut groups = crate::session::services::physics::flushed(server);
    // (a session of several clients: the frame's messages are made once, then each goes to the clients whose view it is in,
    // [`route`]; a lone client takes them all)
    let endpoint_ref = server.loopback.borrow();
    let endpoint = endpoint_ref.as_deref();
    let links = endpoint.map(|endpoint| endpoint.links.borrow());
    let several = links.as_ref().is_some_and(|links| links.len() > 1);
    // (a client cut off hears nothing more: the frame's changes go nowhere, loopback/mod.rs)
    let filter_ref = bridge.filter.borrow();
    let Some(filter) = filter_ref.as_deref().filter(|_| several || !bridge.cut.get()) else {
        crate::session::services::physics::flush_done(server);
        state.terrain.take_changes();
        log.clear();
        return (false, None);
    };
    // (a lone client while the game holds another player, one a harness let in with no client of its own: its frame is routed by
    // view as a session's is, so that player's PlayerGui stays out of its view, and so is each frame until what is hidden there has
    // come back; one look at Players a frame otherwise)
    let mut visibility = Vec::new();
    if let (Some(stream), Some(links)) = (&filter.streaming, &links) {
        let mut stream = stream.borrow_mut();
        if stream.changed(log) {
            for link in links.iter().filter(|link| link.joined.get() && !link.left.get() && !link.cut.get()) {
                stream.update(state, &server.reflection, &filter.withheld, link, &mut visibility);
            }
        }
    }
    let routed = filter.streaming.is_some()
        || several
        || filter.players.and_then(|players| state.dom.get(players)).is_some_and(|players| players.children.len() > 1)
        || endpoint.is_some_and(|endpoint| endpoint.hidden.borrow().hides_any());
    // (how many of each instance's moves this batch still holds: its last one, when it was destroyed, is its destroy)
    let mut moves_left: FxHashMap<InstanceId, u32> = FxHashMap::default();
    for change in log.iter() {
        if let Change::Moved { id, .. } = change {
            *moves_left.entry(*id).or_default() += 1;
        }
    }
    // (a lone client with another player in Players, in a frame with no hierarchy moves: filter by the persistent view cache inline
    // and send straight on the lone bridge, skipping route, Shared, Rc and seal_shared; frames with moves or multi-client sessions
    // go through route for hidden-table transitions and shared batches)
    let lone_routed = !several && routed && moves_left.is_empty() && filter.streaming.is_none();
    let mut views_guard = if lone_routed {
        let live = if bridge.joined.get() && !bridge.left.get() && !bridge.cut.get() { bridge.bit.get() } else { 0 };
        if live == 0 {
            crate::session::services::physics::flush_done(server);
            state.terrain.take_changes();
            log.clear();
            return (false, None);
        }
        endpoint.map(|endpoint| {
            let mut guard = endpoint.views.borrow_mut();
            let cache = guard.get_or_insert_with(|| Box::new(Views::default()));
            if let Some(links) = links.as_deref() {
                cache.prepare(state, filter, links, live);
            }
            guard
        })
    } else {
        None
    };
    let use_route = routed && !lone_routed;
    let session = links.as_ref().filter(|_| use_route);
    let mut tos: Vec<(usize, To)> = Vec::new();
    // (the messages of a client's own moves, by index, and its player: route sends them to the other clients)
    let mut by_client: Vec<(usize, InstanceId)> = Vec::new();
    let reflection = &server.reflection;
    let mut out: Vec<Msg> = if lone_routed { Vec::new() } else { Vec::with_capacity(log.len()) };
    let mut written: FxHashSet<(InstanceId, NameId)> = FxHashSet::default();
    let mut attributed: FxHashSet<(InstanceId, Str)> = FxHashSet::default();
    let mut tagged: FxHashSet<(InstanceId, Str)> = FxHashSet::default();
    // instances whose whole state went out this flush (made, or brought back): their later changes are in it
    let mut whole: FxHashSet<InstanceId> = FxHashSet::default();
    let mut writes = 0u64;
    let mut created = 0u64;
    let mut has_moves = false;
    // (property writes naming an instance that enters the containers later in this batch: each goes out right after that instance,
    // so the client finds the copy it names, as a 0.747 client finds a character the server sets before the model's parent)
    let mut late: Vec<(InstanceId, InstanceId, NameId, Told)> = Vec::new();
    // (the parts to say where they stand, and the roots of the assemblies they are from)
    let mut stands: Vec<InstanceId> = Vec::new();
    let mut standing: FxHashSet<InstanceId> = FxHashSet::default();
    let made = log.take_made();
    log.settle_before();
    {
        let mut lone_views = views_guard.as_mut().and_then(|guard| guard.as_deref_mut());
        let mut iter = log.drain();
        while let Some(change) = iter.next() {
            match change {
                Change::Focus => {}
                Change::Stands(id) => {
                    if state.dom.get(id).is_none() {
                        continue;
                    }
                    let root = crate::session::world::joints::grid_root(state, reflection, id);
                    if !standing.insert(root) {
                        continue;
                    }
                    for &part in crate::session::world::joints::assembly_parts(state, reflection, root).iter() {
                        if sent_and_replicated(state, part) && lone_views.as_deref_mut().is_none_or(|views| views.mask(state, part) != 0) {
                            stands.push(part);
                        }
                    }
                }
                Change::Message(message, to) => {
                    if let Some(views) = lone_views.as_deref_mut() {
                        match to {
                            To::Player(player) if views.player_mask(player) == 0 => continue,
                            To::View | To::Others(_) => match &message {
                                Msg::Fire { id, .. } | Msg::Prop { id, .. } if views.mask(state, *id) == 0 => continue,
                                _ => {}
                            },
                            _ => {}
                        }
                    }
                    // (a track's change goes to the clients that have its Animator, but for one sent whole in this batch, which brought
                    // its playing tracks along (enter_new), and the client it came from: route)
                    if let Msg::Track(track) = &message
                        && (whole.contains(&track.animator)
                            || !sent_and_replicated(state, track.animator)
                            || (session.is_none() && track.except.is_some() && track.except == bridge.player.get().map(|(player, _)| player))
                            || lone_views.as_deref_mut().is_some_and(|views| views.mask(state, track.animator) == 0))
                    {
                        continue;
                    }
                    // (a client's write of a Sound, for the others: one sent whole in this batch has it)
                    if let Msg::Prop { id, .. } = &message
                        && (whole.contains(id) || !sent_and_replicated(state, *id))
                    {
                        continue;
                    }
                    if let To::Others(player) = to {
                        if session.is_some() {
                            by_client.push((out.len(), player));
                        } else if bridge.player.get().is_some_and(|(own, _)| own == player) {
                            continue;
                        }
                    }
                    if session.is_some() {
                        tos.push((out.len(), to));
                    }
                    out.push(message);
                }
                Change::Mesh(id, count) => {
                    if sent_and_replicated(state, id) && !whole.contains(&id)
                        && lone_views.as_deref_mut().is_none_or(|views| views.mask(state, id) != 0)
                        && let Some(binding) = crate::session::meshes_collision::binding(state, id) {
                        // seal counts one message per slot. The shared route counts applications per view below.
                        if count > 1 && session.is_none() {
                            bridge.stats.borrow_mut().messages[Side::Server.index()] += (count - 1) as u64;
                        }
                        out.push(Msg::Mesh { id, binding, count });
                    }
                }
                Change::CollisionGroups => {
                    if let Some(snapshot) = groups.take() {
                        out.push(Msg::CollisionGroups(Box::new(snapshot)));
                    }
                }
                Change::Terrain => {
                    if let Some(changes) = state.terrain.take_changes() {
                        out.push(Msg::Terrain(changes));
                    }
                }
                // (a WorldModel's own groups as they are now, in the place of their first change, to the copy the client has; one
                // sent whole in this flush took them with its tree)
                Change::WorldGroups(id) => {
                    if sent_and_replicated(state, id)
                        && lone_views.as_deref_mut().is_none_or(|views| views.mask(state, id) != 0)
                        && let Some(snapshot) = crate::session::services::physics::flushed_model(server, id)
                    {
                        out.push(Msg::WorldGroups { id, snapshot: Box::new(snapshot) });
                    }
                }
                Change::Moved { id, parent, inside, was, gone, by, .. } => {
                    let left = moves_left.get_mut(&id).map_or(0, |count| {
                        *count -= 1;
                        *count
                    });
                    let before = out.len();
                    created += flush_move(server, state, reflection, filter, Step { id, parent, inside, was, gone, last: left == 0 }, &moves_left, &mut out, &mut whole);
                    // (a client's own move: that client made it already)
                    if let Some(player) = by {
                        if session.is_some() {
                            by_client.extend((before..out.len()).map(|index| (index, player)));
                        } else if bridge.player.get().is_some_and(|(own, _)| own == player) {
                            out.truncate(before);
                        }
                    }
                    if !has_moves {
                        has_moves = out[before..].iter().any(|message| matches!(message, Msg::Parent { .. } | Msg::Detach { .. }));
                    }
                    if !late.is_empty() {
                        let state = &*state;
                        late.retain(|&(target, holder, name, told)| {
                            if !sent_and_replicated(state, target) {
                                return true;
                            }
                            out.push(Msg::Prop { id: holder, name, value: late_value(state, reflection, holder, name), told });
                            false
                        });
                    }
                }
                // (its inputs as they are now, with nothing after them for what the server wrote since: Studio 0.751,
                // tools/parity/probes/loopback/studio_vehicle_seat_input.luau)
                Change::Back(id) => {
                    let (mut next, mut under) = (Some(id), Vec::new());
                    while let Some(id) = next {
                        if sent_and_replicated(state, id) {
                            seats_back(state, reflection, id, &mut out);
                            let inputs = state.ownership.inputs.filter(|inputs| state.dom.at(id).class == inputs.class);
                            written.extend(inputs.iter().flat_map(|inputs| inputs.names.as_flattened()).map(|&name| (id, name)));
                        }
                        under.extend(made.get(&id).into_iter().flatten().rev());
                        next = under.pop();
                    }
                }
                // (what the server writes of a Sound after a client's write goes out again behind it, so that all end with the server's)
                Change::Before(id, name, _) => {
                    written.remove(&(id, name));
                }
                Change::Prop(..) | Change::Was(..) => {
                    let (id, name, quiet, was) = match change {
                        Change::Prop(id, name, quiet) => (id, name, quiet, None),
                        Change::Was(id, name, quiet, value) => (id, name, quiet, Some(value)),
                        _ => continue,
                    };
                    if whole.contains(&id) {
                        continue;
                    }
                    let Some(instance) = state.dom.get(id) else { continue };
                    let replicated = instance.flags & (flags::SENT | flags::REPLICATED) == flags::SENT | flags::REPLICATED
                        || (instance.flags & (flags::SENT | flags::REPLICATED) == flags::SENT && Some(instance.class) == filter.player);
                    if !replicated {
                        continue;
                    }
                    if let Some(views) = lone_views.as_deref_mut()
                        && views.mask_of_instance(state, id, instance) == 0
                    {
                        continue;
                    }
                    if written.is_empty() && iter.len() > 4 {
                        written.reserve(iter.len() + 1);
                    }
                    if !written.insert((id, name)) {
                        continue;
                    }
                    let class = instance.class;
                    match filter.way(reflection, class, name) {
                        Way::Always => {}
                        // (a part's velocity in a world arrives as its physics do)
                        Way::Whole { .. } if filter.velocities.contains(&Some(name)) && filter.world.is_some_and(|world| crate::session::world::in_engine::world_root_of(state, reflection, world, id).is_some()) => {}
                        Way::Whole { .. } | Way::Never => continue,
                    }
                    let (author, quiet) = if state.ownership.owner_writes.is_empty() { (None, quiet) }
                        else { state.ownership.owner_writes.get(&(id, name)).copied().unwrap_or((None, quiet)) };
                    if let Some(player) = author {
                        if session.is_some() {
                            by_client.push((out.len(), player));
                        } else if bridge.player.get().is_some_and(|(own, _)| own == player) { continue; }
                    }
                    let value = was.as_ref().or_else(|| state.dom.raw_get(id, name)).filter(|value| !filter.kept_seat(state, id, name, value))
                        .and_then(|value| super::wire::portable_property(reflection, class, name, value)).unwrap_or(Value::Nil);
                    writes += 1;
                    if let Value::Instance(target) = value
                        && !sent_and_replicated(state, target)
                        && moves_left.get(&target).is_some_and(|&left| left > 0)
                    {
                        late.push((target, id, name, Told::of(quiet)));
                        continue;
                    }
                    if lone_routed && out.is_empty() {
                        out.reserve(iter.len() + 1);
                    }
                    out.push(Msg::Prop { id, name, value, told: Told::of(quiet) });
                }
                Change::Attr(id, name) => {
                    if whole.contains(&id) || !sent_and_replicated(state, id) {
                        continue;
                    }
                    if let Some(views) = lone_views.as_deref_mut()
                        && views.mask(state, id) == 0
                    {
                        continue;
                    }
                    if !attributed.insert((id, name.clone())) {
                        continue;
                    }
                    let value = state.dom.at(id).attribute(name.as_bytes()).and_then(super::wire::portable_attribute).unwrap_or(Value::Nil);
                    out.push(Msg::Attr { id, name, value });
                }
                Change::Tag(id, tag) => {
                    if whole.contains(&id) || !sent_and_replicated(state, id) {
                        continue;
                    }
                    if let Some(views) = lone_views.as_deref_mut()
                        && views.mask(state, id) == 0
                    {
                        continue;
                    }
                    if !tagged.insert((id, tag.clone())) {
                        continue;
                    }
                    let added = state.dom.at(id).cold().tags.contains(&tag);
                    out.push(Msg::Tag { id, tag, added });
                }
            }
        }
    }
    // (what still names an instance the client lacks goes out as it is: the client reads it as nil)
    for (_, holder, name, told) in late {
        out.push(Msg::Prop { id: holder, name, value: late_value(state, reflection, holder, name), told });
    }
    // (one whose CFrame was written this frame goes out with its Changed)
    if !stands.is_empty() && let Some(cframe) = reflection.name_id("CFrame") {
        for id in stands.into_iter().filter(|&id| !whole.contains(&id) && !written.contains(&(id, cframe))) {
            out.push(Msg::Prop { id, name: cframe, value: late_value(state, reflection, id, cframe), told: Told::Moved });
        }
    }
    // (the WorldModels whose groups changed but which the client has no copy of: they log a marker again at their next change)
    crate::session::services::physics::flush_done(server);
    if let (Some(endpoint), Some(links)) = (endpoint, session) {
        if !attributed.is_empty() || !written.is_empty() || !by_client.is_empty() {
            bridge.ranks.borrow_mut().setup_writes(&out);
        }
        if !visibility.is_empty() {
            // A real move or a freshly created tree already evaluates its current visibility in route.
            let mut covered = FxHashSet::default();
            for message in &out {
                match message {
                    Msg::Tree { nodes, .. } => covered.extend(nodes.iter().map(|node| node.id)),
                    Msg::Parent { id, .. } | Msg::Detach { id } | Msg::Destroy { id } => { covered.insert(*id); }
                    _ => {}
                }
            }
            for id in visibility {
                if covered.insert(id) && sent_and_replicated(state, id)
                    && let Some(parent) = state.dom.at(id).parent
                {
                    out.push(Msg::Parent { id, parent: Some(parent) });
                }
            }
        }
        route(server, endpoint, state, links.as_slice(), filter, out, tos, &by_client, has_moves || filter.streaming.is_some());
        return (true, None);
    }
    if writes != 0 || created != 0 {
        let mut stats = bridge.stats.borrow_mut();
        stats.writes += writes;
        stats.created += created;
    }
    (false, (!out.is_empty()).then_some(out))
}

/// A server frame's messages in a session of several clients ([`flush`]), each to the clients whose view it is in: a remote
/// message to whom it was sent (`tos`: by its place in `out`), a change of an instance to the clients that see the instance
/// ([`Views`]: another player's PlayerGui is out of a client's view, as ServerStorage is). An instance that goes out of a
/// client's view (into another player's PlayerGui) leaves that client's DataModel as one going out of the containers does, and
/// what changes while it is out does not reach it; one coming into its view arrives as one coming back into the containers (a
/// copy it holds) or as a new one (one only ever in another player's PlayerGui) ([`reveal`]; measured, a 0.747 session of two
/// clients: clients_private.luau). The list is made once and shared ([`super::bridge::Shared`]); each bridge seals it with
/// its count. `by_client`: the messages of a client's own moves, by index, with its player, which they do not go to.
#[allow(clippy::too_many_arguments)]
fn route(server: &Engine, endpoint: &Endpoint, state: &State, links: &[Rc<Bridge>], filter: &Filter, out: Vec<Msg>, tos: Vec<(usize, To)>, by_client: &[(usize, InstanceId)], moves: bool) {
    let reflection = &server.reflection;
    let live = links.iter().filter(|link| link.joined.get() && !link.left.get() && !link.cut.get()).fold(0u64, |mask, link| mask | link.bit.get());
    let mut views_guard = endpoint.views.borrow_mut();
    let views = views_guard.get_or_insert_with(|| Box::new(Views::default()));
    views.prepare(state, filter, links, live);
    let mut hidden = endpoint.hidden.borrow_mut();
    let streaming = filter.streaming.as_ref().map(|stream| stream.borrow());
    let outside = |id| streaming.as_ref().map_or(0, |stream| stream.mask(id));
    // (the clients that `id` is away from with something above it too: a whole Model out of their streaming range. Nothing moves or streams while
    // the messages are routed: each instance above is looked at once)
    let (mut within, mut path) = (FxHashMap::default(), Vec::new());
    let mut away = |hidden: &HiddenTable, id| hidden.any_bits(id) | if streaming.is_some() { outside_with(state, &outside, &mut within, &mut path, id) } else { 0 };
    // (the clients that a VehicleSeat came into the view of, with its inputs as they are now: what the server wrote to them since is in that)
    let inputs = state.ownership.inputs.as_ref();
    let mut brought: FxHashMap<InstanceId, u64> = FxHashMap::default();
    let mut shared: super::bridge::Shared = Vec::with_capacity(out.len());
    let mut all_count = 0usize;
    let mut all_created = 0u64;
    let mut all_writes = 0u64;
    let mut has_partial = false;
    let link_count = links.len();
    let mut push = |shared: &mut super::bridge::Shared, per: &mut [(usize, u64, u64); 64], mask: u64, message: Msg| {
        if mask == 0 {
            return;
        }
        let (count, created, writes) = match &message {
            Msg::Tree { nodes, .. } => (1, nodes.len() as u64, 0),
            Msg::Prop { .. } => (1, 0, 1),
            Msg::Mesh { count, .. } => (*count, 0, 0),
            _ => (1, 0, 0),
        };
        if mask == live {
            all_count += count;
            all_created += created;
            all_writes += writes;
        } else {
            if !has_partial {
                per[..link_count].fill((0, 0, 0));
                has_partial = true;
            }
            let mut bits = mask;
            while bits != 0 {
                let slot = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let entry = &mut per[slot];
                entry.0 += count;
                entry.1 += created;
                entry.2 += writes;
            }
        }
        shared.push((mask, message));
    };
    let mut to_idx = 0usize;
    let mut by_idx = 0usize;
    let all = live;
    for (index, message) in out.into_iter().enumerate() {
        // (what a tree makes is new to every client: what was noted of it before, below a hidden instance in a Camera, is void)
        if let Msg::Tree { nodes, .. } = &message {
            nodes.iter().for_each(|node| hidden.remove(node.id));
        }
        let to = if to_idx < tos.len() && tos[to_idx].0 == index {
            let to = tos[to_idx].1;
            to_idx += 1;
            Some(to)
        } else {
            None
        };
        // (a client's own move goes to the others)
        let live = if by_idx < by_client.len() && by_client[by_idx].0 == index {
            by_idx += 1;
            all & !views.player_mask(by_client[by_idx - 1].1)
        } else {
            all
        };
        if let Some(to @ (To::All | To::Player(_))) = to {
            let mask = match to {
                To::Player(player) => views.player_mask(player),
                _ => live,
            };
            push(&mut shared, &mut views.per, mask, message);
            continue;
        }
        if let Msg::Tree { parent, nodes, groups } = &message
            && streaming.is_some() && nodes.iter().any(|node| outside(node.id) != 0)
        {
            let mask = views.mask(state, *parent) & !hidden.any_bits(*parent);
            for link in links {
                let bit = link.bit.get() & live;
                if bit == 0 { continue }
                let mut indices = vec![None; nodes.len()];
                let mut shown = Vec::new();
                for (i, node) in nodes.iter().enumerate() {
                    let mapped = node.parent.and_then(|p| indices[p as usize]);
                    if bit & mask == 0 || outside(node.id) & bit != 0 || node.parent.is_some() && mapped.is_none() {
                        hidden.set_lacks(node.id, bit);
                    } else {
                        indices[i] = Some(shown.len() as u32);
                        shown.push(Node { parent: mapped, ..node.clone() });
                    }
                }
                if !shown.is_empty() {
                    let groups = groups.iter().filter_map(|(at, group)| indices[*at as usize].map(|index| (index, group.clone()))).collect();
                    push(&mut shared, &mut views.per, bit, Msg::Tree { parent: *parent, nodes: shown, groups });
                }
            }
            continue;
        }
        // (a player coming into Players brings its PlayerGui, which its own client alone sees: the others take the tree without it
        // and lack what is in it, a player with no client of its own (a harness's Context.Join) its own to none)
        if let Msg::Tree { parent, nodes, groups } = &message
            && let Some((from, to)) = views.gui_in_player_tree(*parent, nodes)
        {
            let mut mask = views.mask(state, *parent);
            if moves {
                mask &= !hidden.any_bits(*parent);
            }
            let owner = mask & views.player_mask(nodes[0].id);
            let others = mask & !owner;
            for node in nodes {
                hidden.set_lacks(node.id, live & !mask);
            }
            for node in &nodes[from..to] {
                hidden.set_lacks(node.id, others);
            }
            let without = (others != 0).then(|| without_subtree(*parent, nodes, groups, from, to));
            push(&mut shared, &mut views.per, owner, message);
            if let Some(without) = without {
                push(&mut shared, &mut views.per, others, without);
            }
            continue;
        }
        let mask = match &message {
            Msg::CollisionGroups(_) | Msg::Terrain(_) => live,
            Msg::Tree { parent, nodes, .. } => {
                let mut mask = views.mask(state, *parent);
                if moves {
                    mask &= !hidden.any_bits(*parent);
                }
                // (the clients it does not reach lack it: it reaches them whole if it comes into their view)
                let lacking = live & !mask;
                if lacking != 0 {
                    for node in nodes {
                        hidden.set_lacks(node.id, lacking);
                    }
                }
                mask
            }
            &Msg::Parent { id, parent } => {
                let after = match parent {
                    Some(parent) => {
                        let mask = views.mask(state, parent) & !outside(id);
                        if moves { mask & !hidden.any_bits(parent) } else { mask }
                    }
                    None => live,
                };
                let (lacks, stale) = hidden.bits(id);
                let hid = lacks | stale;
                let stayed = live & !hid & after;
                let leaving = live & !hid & !after;
                let entering = live & hid & after;
                if parent.is_some() && hidden.tells_any() {
                    let far = away(&hidden, id);
                    still_back(state, reflection, &mut hidden, id, stayed & !far, |to, told| {
                        if let Msg::Prop { id, .. } = told { *brought.entry(id).or_insert(0) |= to; }
                        push(&mut shared, &mut views.per, to, told);
                    });
                    hidden.waits_there(state, id, stayed & far, &outside);
                }
                push(&mut shared, &mut views.per, stayed, message);
                if leaving != 0 {
                    // (out of its view: its copy leaves its DataModel, as for a move out of the containers)
                    push(&mut shared, &mut views.per, leaving, Msg::Parent { id, parent: None });
                    hidden.hide_tree(state, id, leaving, Hidden::Stale);
                }
                if entering != 0
                    && let Some(parent) = parent
                {
                    let mut messages = Vec::new();
                    let mut bits = entering;
                    while bits != 0 {
                        let slot = bits.trailing_zeros();
                        let bit = 1u64 << slot;
                        bits &= bits - 1;
                        messages.clear();
                        let far = away(&hidden, parent) & bit;
                        reveal(server, state, reflection, filter, &mut hidden, &outside, bit, id, parent, &mut messages);
                        for revealed in messages.drain(..) {
                            // (what holds it is away from the client itself: it hears that this is back as it comes to hear of that)
                            if let &(Msg::Prop { id, told: Told::Back, .. } | Msg::SeatsBack { id, .. }) = &revealed && far != 0 {
                                hidden.untold_there(state, id, bit, &outside);
                                continue;
                            }
                            match &revealed {
                                Msg::Prop { id, told: Told::Back, .. } => *brought.entry(*id).or_insert(0) |= bit,
                                Msg::Tree { nodes, .. } => for node in nodes.iter().filter(|node| inputs.is_some_and(|inputs| inputs.class == node.class)) {
                                    *brought.entry(node.id).or_insert(0) |= bit;
                                },
                                _ => {}
                            }
                            push(&mut shared, &mut views.per, bit, revealed);
                        }
                    }
                }
                continue;
            }
            &Msg::Detach { id } => {
                let mask = views.mask(state, id);
                if moves { mask & !hidden.any_bits(id) } else { mask }
            }
            // (a VehicleSeat back out of a client's streaming range stays away from it, and gets its inputs as it streams in: reveal)
            &(Msg::Prop { id, told: Told::Back, .. } | Msg::SeatsBack { id, .. }) if streaming.is_some() => {
                views.mask(state, id) & !away(&hidden, id)
            }
            Msg::Prop { id, .. } | Msg::SeatsBack { id, .. } | Msg::Mesh { id, .. } | Msg::Attr { id, .. } | Msg::Attributes { id, .. } | Msg::Tag { id, .. } | Msg::WorldGroups { id, .. } | Msg::Fire { id, .. } | Msg::Import { id, .. } => {
                let mut mask = views.mask(state, *id);
                if let Msg::Prop { name, told, .. } = &message && *told != Told::Back && !brought.is_empty() && inputs.is_some_and(|inputs| inputs.names.as_flattened().contains(name)) {
                    mask &= !brought.get(id).copied().unwrap_or(0);
                }
                if moves { mask & !hidden.any_bits(*id) } else { mask }
            }
            &Msg::Destroy { id } => {
                // (a client whose view it is out of has its copy destroyed all the same)
                live & !hidden.lacks(id)
            }
            // (to the clients that see its Animator, but the one whose track it is a copy of)
            Msg::Track(track) => {
                let mask = views.mask(state, track.animator);
                let mask = if moves { mask & !hidden.any_bits(track.animator) } else { mask };
                track.except.map_or(mask, |player| mask & !views.player_mask(player))
            }
            Msg::Event { .. } | Msg::Invoke { .. } | Msg::Return { .. } | Msg::Tool { .. } | Msg::Sound { .. } | Msg::Physics(_) | Msg::Camera(_) => live,
        };
        if let &(Msg::Prop { id, told: Told::Back, .. } | Msg::SeatsBack { id, .. }) = &message { hidden.take_untold(id, mask); }
        push(&mut shared, &mut views.per, mask & !(all & !live), message);
    }
    drop(hidden);
    // each client's counts: its messages, the instances it was sent, the writes
    let shared = Rc::new(shared);
    for link in links {
        let bit = link.bit.get();
        let slot = bit.trailing_zeros() as usize;
        let is_live = live & bit != 0;
        let (p_count, p_created, p_writes) = if has_partial { views.per[slot] } else { (0, 0, 0) };
        let count = p_count + if is_live { all_count } else { 0 };
        let created = p_created + if is_live { all_created } else { 0 };
        let writes = p_writes + if is_live { all_writes } else { 0 };
        if created != 0 || writes != 0 {
            let mut stats = link.stats.borrow_mut();
            stats.writes += writes;
            stats.created += created;
        }
        link.seal_shared(&shared, count);
    }
}

/// The clients that `id` isn't streamed to, by itself or with something above it (`outside`: those that an instance isn't streamed to itself).
/// `known`: what was worked out before in the same tree; `path`: scratch, empty again.
fn outside_with(state: &State, outside: &dyn Fn(InstanceId) -> u64, known: &mut FxHashMap<InstanceId, u64>, path: &mut Vec<InstanceId>, id: InstanceId) -> u64 {
    let (mut next, mut mask) = (Some(id), 0);
    while let Some(at) = next {
        if let Some(&found) = known.get(&at) {
            mask = found;
            break;
        }
        if crate::session::testing::on() { LOOKED_ABOVE.with(|looked| looked.set(looked.get() + 1)); }
        path.push(at);
        next = state.dom.at(at).parent;
    }
    while let Some(at) = path.pop() {
        mask |= outside(at);
        known.insert(at, mask);
    }
    mask
}

/// A [`Msg::Tree`] under `parent` of `nodes` without those in `from..to` (a subtree: [`Views::gui_in_player_tree`]), the indices
/// after it moved up
fn without_subtree(parent: InstanceId, nodes: &[Node], groups: &[(u32, crate::session::services::physics::Snapshot)], from: usize, to: usize) -> Msg {
    let gap = (to - from) as u32;
    let shift = |at: u32| if at as usize >= to { at - gap } else { at };
    let nodes = nodes[..from].iter().chain(&nodes[to..]).map(|node| Node { parent: node.parent.map(shift), ..node.clone() }).collect();
    let groups = groups.iter().filter(|(at, _)| !(from..to).contains(&(*at as usize))).map(|(at, snapshot)| (shift(*at), snapshot.clone())).collect();
    Msg::Tree { parent, nodes, groups }
}

/// What one client gets of the server's `id`, coming into its view under `parent` (out of another player's PlayerGui), as it
/// is now: a new tree for one it lacks (what below it the client holds a copy of comes back after it), or for a copy it holds,
/// what a copy coming back into the containers takes ([`re_enter`]'s whole state), then each of its children in turn.
/// `hidden`: the session's table; `bit`: the client's bit (what comes into view clears it); `outside`: the clients an instance
/// below it is not streamed to ([`Streaming::mask`]), which it stays hidden from.
#[allow(clippy::too_many_arguments)]
fn reveal(server: &Engine, state: &State, reflection: &Reflection, filter: &Filter, hidden: &mut HiddenTable, outside: &dyn Fn(InstanceId) -> u64, bit: u64, id: InstanceId, parent: InstanceId, out: &mut Vec<Msg>) {
    let Some(why) = hidden.take_for(id, bit) else {
        out.push(Msg::Parent { id, parent: Some(parent) });
        return;
    };
    match why {
        Hidden::Lacks => {
            let mut nodes: Vec<Node> = Vec::new();
            let mut known: Vec<(InstanceId, InstanceId)> = Vec::new();
            let mut stack: Vec<(InstanceId, Option<u32>)> = vec![(id, None)];
            while let Some((node, at)) = stack.pop() {
                let Some(instance) = state.dom.get(node) else { continue };
                if node != id && (instance.flags & flags::REPLICATED == 0 || outside(node) & bit != 0) {
                    continue;
                }
                if node != id && hidden.get_for(node, bit) == Some(Hidden::Stale) {
                    if let Some(at) = at {
                        known.push((node, nodes[at as usize].id));
                    }
                    continue;
                }
                hidden.take_for(node, bit);
                hidden.take_untold(node, bit);
                let index = nodes.len() as u32;
                nodes.push(node_of(state, reflection, filter, node, at));
                stack.extend(instance.children.iter().rev().map(|&child| (child, Some(index))));
            }
            let groups = crate::session::services::physics::sent_models(server, nodes.iter().map(|node| node.id)).into_boxed_slice();
            out.push(Msg::Tree { parent, nodes, groups });
            for (node, node_parent) in known {
                reveal(server, state, reflection, filter, hidden, outside, bit, node, node_parent, out);
            }
        }
        Hidden::Stale => {
            seats_back(state, reflection, id, out);
            out.push(Msg::Detach { id });
            whole_state(state, reflection, filter, id, out);
            out.push(Msg::Parent { id, parent: Some(parent) });
            let children: Vec<InstanceId> = state.dom.at(id).children.iter().copied().filter(|&child| state.dom.at(child).flags & flags::REPLICATED != 0).collect();
            for child in children {
                if outside(child) & bit != 0 { continue }
                if hidden.is_hidden_for(child, bit) {
                    reveal(server, state, reflection, filter, hidden, outside, bit, child, id, out);
                } else {
                    still_back(state, reflection, hidden, child, bit, |_, told| out.push(told));
                }
            }
        }
    }
}

/// What a client copy coming back into the containers takes of its instance, before it enters (measured, a 0.747 session's
/// clients, clients_private.luau, an instance back from ServerStorage and from another player's PlayerGui alike): each
/// replicated property (a changed one's Changed fires, before the AncestryChanged of the entry; a ViewportFrame's view has none:
/// viewport_current_camera.luau; one the server never gave a camera brings a new frame's view, and the client's CurrentCamera stays: Studio
/// 0.751, a play test's client, what SerializeInstancesAsync writes of nine frames, eight of them away and back or moved), and the server's attributes in place of the copy's, the client's own gone, with no AttributeChanged
fn whole_state(state: &State, reflection: &Reflection, filter: &Filter, id: InstanceId, out: &mut Vec<Msg>) {
    if let Some(binding) = crate::session::meshes_collision::binding(state, id) { out.push(Msg::Mesh { id, binding, count: 1 }); }
    let class = state.dom.at(id).class;
    let inputs = state.ownership.inputs.filter(|inputs| inputs.class == class).map(|inputs| inputs.names);
    for (name, value) in state.dom.at(id).props().iter() {
        let way = filter.way(reflection, class, name);
        // (a VehicleSeat's inputs came before this: seats_back)
        if way != Way::Never
            && !inputs.is_some_and(|inputs| inputs.as_flattened().contains(&name))
            && let Some(value) = super::wire::portable_property(reflection, class, name, value)
        {
            let silent = way == (Way::Whole { changed: false }) || state.cameras.is_view(name);
            let value = if filter.kept_seat(state, id, name, &value) { Value::Nil } else { value };
            out.push(Msg::Prop { id, name, value, told: if silent { Told::Silently } else { Told::Changed } });
        }
    }
    // (a view the frame doesn't store is its class's)
    let view = state.cameras.view_names.filter(|names| names.frame == class).map(|names| [names.kept_cframe, names.kept_fov]);
    for name in view.into_iter().flatten().filter(|&name| state.dom.at(id).stored(name).is_none()) {
        out.push(Msg::Prop { id, name, value: late_value(state, reflection, id, name), told: Told::Silently });
    }
    let attributes: Vec<(Str, Value)> = state.dom.at(id).cold().attributes.iter().filter_map(|(name, value)| super::wire::portable_attribute(value).map(|value| (name.clone(), value))).collect();
    out.push(Msg::Attributes { id, attributes });
}

/// What a client hears first of a VehicleSeat that comes back into the containers: its inputs, those nobody wrote on the server too, as the
/// client may have written its copy's meanwhile. Steer comes before Throttle and a float before its whole number (Studio 0.751:
/// tools/parity/probes/loopback/studio_vehicle_seat_input.luau). Of those of the place's Studio hierarchy below `id` that no script of the server
/// has looked at yet it hears that they are back.
fn seats_back(state: &State, reflection: &Reflection, id: InstanceId, out: &mut Vec<Msg>) {
    let instance = state.dom.at(id);
    if let Some(inputs) = state.ownership.inputs.filter(|inputs| instance.class == inputs.class) {
        out.extend(inputs.names.into_iter().rev().flatten().map(|name| Msg::Prop { id, name, value: late_value(state, reflection, id, name), told: Told::Back }));
    }
    if instance.flags & flags::MATERIALIZED == 0 && let Some(node) = state.ownership.studio_seats.node_of(state, id) {
        out.push(Msg::SeatsBack { id, node });
    }
}

/// What a script of the server first looked at while `id` was out of the view of some of the clients in `bits`, `id` itself or below it: as it comes
/// into their view they hear that its VehicleSeats are back ([`seats_back`]), each message as `tell` takes it, with the clients it is for.
fn still_back(state: &State, reflection: &Reflection, hidden: &mut HiddenTable, id: InstanceId, bits: u64, mut tell: impl FnMut(u64, Msg)) {
    if !hidden.tells_any() { return }
    let (mut under, mut told) = (vec![id], Vec::new());
    while let Some(id) = under.pop() {
        let to = hidden.take_untold(id, bits);
        if to == 0 { continue }
        if sent_and_replicated(state, id) { seats_back(state, reflection, id, &mut told) }
        told.drain(..).for_each(|message| tell(to, message));
        under.extend(state.dom.at(id).children.iter().rev());
    }
}

/// [`Msg::SeatsBack`] on the client: its own VehicleSeats there are as the server's are when a script first looks at them.
fn take_seats_back(client: &Engine, endpoint: &Endpoint, copy: InstanceId, node: u32) {
    let hooks = client.hooks.borrow();
    let mut state = client.state.borrow_mut();
    let Some(inputs) = state.ownership.inputs else { return };
    for seat in crate::session::world::ownership::came_back(&mut state, &endpoint.lazy.borrow(), copy, node) {
        for name in inputs.names.into_iter().rev().flatten() {
            apply_property(client, &mut state, &hooks, seat, name, (Value::Number(0.0), None), Told::Back);
        }
    }
}

/// A property's value as it goes out now (flush_and_seal's writes held back for the instance they name)
fn late_value(state: &State, reflection: &Reflection, id: InstanceId, name: NameId) -> Value {
    let class = state.dom.at(id).class;
    state.dom.raw_get(id, name).and_then(|value| super::wire::portable_property(reflection, class, name, value)).unwrap_or(Value::Nil)
}

/// An instance the client has a copy of (or will, from a message already sealed) that replicates now
#[inline]
pub(crate) fn sent_and_replicated(state: &State, id: InstanceId) -> bool {
    state.dom.get(id).is_some_and(|instance| instance.flags & (flags::SENT | flags::REPLICATED) == flags::SENT | flags::REPLICATED)
}

/// One logged move ([`Change::Moved`]); `last`: the batch holds no later move of the instance
struct Step {
    id: InstanceId,
    parent: Option<InstanceId>,
    inside: bool,
    was: bool,
    gone: bool,
    last: bool,
}

/// What one move of an instance comes to, in its place (every move of a frame arrives: Studio 0.747,
/// replication_same_frame_moves.luau): a tree the client makes (a new instance entering, at the parent this move gave it), a
/// move of the client's copy within the containers or out of them, the copy coming back ([`re_enter`]), a destroy (the last move
/// of an instance destroyed in the containers: `gone`), or nothing (a move out of the containers the whole time, or of what the
/// client never had). An instance destroyed out of the containers goes as its last move did, its copy kept.
/// Returns how many instances it made.
#[allow(clippy::too_many_arguments)]
fn flush_move(server: &Engine, state: &mut State, reflection: &Reflection, filter: &Filter, step: Step, pending: &Pending, out: &mut Vec<Msg>, whole: &mut FxHashSet<InstanceId>) -> u64 {
    let id = step.id;
    let Some(instance) = state.dom.get(id) else { return 0 };
    let sent = instance.flags & flags::SENT != 0;
    if instance.flags & flags::DESTROYED != 0 && step.last {
        if !sent {
            return 0;
        }
        if step.gone {
            out.push(Msg::Destroy { id });
            return 0;
        }
    }
    match (step.inside, sent) {
        (true, false) => {
            let Some(parent) = step.parent else { return 0 };
            enter_new(server, state, reflection, filter, id, parent, pending, out, whole)
        }
        (true, true) if step.was => {
            out.push(Msg::Parent { id, parent: step.parent });
            0
        }
        (true, true) => match step.parent {
            Some(parent) => re_enter(server, state, reflection, filter, id, parent, pending, out, whole),
            None => 0,
        },
        (false, true) if step.was => {
            out.push(Msg::Parent { id, parent: None });
            0
        }
        _ => 0,
    }
}

/// How many moves of each instance the batch holds after the one being sealed
type Pending = FxHashMap<InstanceId, u32>;

/// Whether `node` (below an instance entering the containers) goes with it: not when a later move of the batch is its own (it
/// came under it after this move, and that move sends it); else its flag says so while the instance is still in the
/// containers when the batch is sealed, and one that left again in the same frame takes its whole subtree (flags cleared)
fn goes_along(state: &State, reflection: &Reflection, filter: &Filter, node: InstanceId, flagged: bool, pending: &Pending) -> bool {
    !filter.withheld.holds(state, reflection, node) && (!flagged || state.dom.at(node).flags & flags::REPLICATED != 0) && pending.get(&node).is_none_or(|&count| count == 0)
}

/// A new instance entering the containers under `parent`: the client makes its tree; what the client already has below it
/// (moved in while it was out of them) is not in the tree and comes back after it ([`re_enter`]). Returns how many it made.
#[allow(clippy::too_many_arguments)]
fn enter_new(server: &Engine, state: &mut State, reflection: &Reflection, filter: &Filter, id: InstanceId, parent: InstanceId, pending: &Pending, out: &mut Vec<Msg>, whole: &mut FxHashSet<InstanceId>) -> u64 {
    let mut known: Vec<(InstanceId, InstanceId)> = Vec::new();
    let nodes = tree_of(state, reflection, filter, id, whole, pending, &mut known);
    let mut made = nodes.len() as u64;
    let groups = crate::session::services::physics::sent_models(server, nodes.iter().map(|node| node.id)).into_boxed_slice();
    // (an Animator in it brings the tracks it plays: animation/mod.rs carried)
    let animators: Vec<InstanceId> = nodes.iter().filter(|node| Some(node.class) == filter.animator).map(|node| node.id).collect();
    let tracks = if animators.is_empty() { Vec::new() } else { crate::session::animation::carried(server, state, |animator| animators.contains(&animator)) };
    out.push(Msg::Tree { parent, nodes, groups });
    out.extend(tracks.into_iter().map(|track| Msg::Track(Box::new(track))));
    for (node, node_parent) in known {
        made += re_enter(server, state, reflection, filter, node, node_parent, pending, out, whole);
    }
    made
}

/// An instance the client has a copy of coming back into the containers under `parent` (in the frame it left or later): a
/// client takes the tree as one it knows (Studio 0.747, replication_reentry_tree.luau). Each instance of it, from the top, in
/// GetDescendants' order: its copy's children leave it (`Detach`), it enters under its parent, then its children (as the
/// server has them now) do the same in turn; a child the client has no copy of (made while it was out) arrives as a new tree
/// in its place. A child the server took out meanwhile stays out (its move then never arrived), and one moved elsewhere in the
/// tree enters there. Only instances still in the containers at flush bring current state. A copy takes it before it enters,
/// a WorldModel's groups before the first message. Returns how many instances the client made.
#[allow(clippy::too_many_arguments)]
fn re_enter(server: &Engine, state: &mut State, reflection: &Reflection, filter: &Filter, id: InstanceId, parent: InstanceId, pending: &Pending, out: &mut Vec<Msg>, whole: &mut FxHashSet<InstanceId>) -> u64 {
    let flagged = state.dom.at(id).flags & flags::REPLICATED != 0;
    let at = out.len();
    let mut groups: Vec<Msg> = Vec::new();
    let mut made = 0;
    let mut stack = vec![(id, parent)];
    while let Some((node, node_parent)) = stack.pop() {
        let flags_now = state.dom.at(node).flags;
        let replicated = flags_now & flags::REPLICATED != 0;
        if flags_now & flags::SENT == 0 {
            if replicated {
                made += enter_new(server, state, reflection, filter, node, node_parent, pending, out, whole);
            }
            continue;
        }
        out.push(Msg::Detach { id: node });
        // Replay even a brief return, but keep the copy stale if the instance has already left again.
        if replicated && flags_now & flags::STALE != 0 {
            state.dom.at_mut(node).flags &= !flags::STALE;
            whole.insert(node);
            whole_state(state, reflection, filter, node, out);
            // A returning VehicleSeat takes even an unwritten MaxSpeed over the client's own (Studio 0.751, studio_vehicle_seat_input).
            if state.ownership.inputs.is_some_and(|inputs| inputs.class == state.dom.at(node).class)
                && let Some(name) = reflection.name_id("MaxSpeed")
                && state.dom.at(node).stored(name).is_none()
            {
                out.push(Msg::Prop { id: node, name, value: late_value(state, reflection, node, name), told: Told::Changed });
            }
            groups.extend(crate::session::services::physics::sent_models(server, std::iter::once(node)).into_iter().map(|(_, snapshot)| Msg::WorldGroups { id: node, snapshot: Box::new(snapshot) }));
        }
        out.push(Msg::Parent { id: node, parent: Some(node_parent) });
        stack.extend(state.dom.at(node).children.iter().rev().filter(|&&child| goes_along(state, reflection, filter, child, flagged, pending)).map(|&child| (child, node)));
    }
    out.splice(at..at, groups);
    made
}

/// [`fill_copy`] from a shared `&Node` (avoids cloning `node.props` and empty attributes/tags per client of a session)
fn fill_copy_ref(state: &mut State, reflection: &Reflection, copy: InstanceId, node: &Node, (refs, attribute_refs): RefLists<'_>) {
    if let Some(mesh) = &node.mesh { crate::session::meshes_collision::receive(state, copy, mesh.clone()); }
    let next_props = if let Some((table, idx)) = &node.plan_props {
        crate::session::dom::Props::Plan(table.clone(), *idx)
    } else {
        let mut props: Vec<(NameId, Value)> = Vec::with_capacity(node.props.len());
        for (name, value) in &node.props {
            match value.as_instance() {
                Some(instance) => refs.push((copy, *name, instance)),
                None => props.push((*name, value.clone())),
            }
        }
        crate::session::dom::Props::from(props)
    };
    let target = state.dom.at_mut(copy);
    target.set_props(next_props);
    if let Some((table, idx)) = &node.plan_attributes {
        target.set_attributes(crate::session::dom::Attributes::Plan(table.clone(), *idx));
    } else if !node.attributes.is_empty() {
        for (name, value) in node.attributes.iter() {
            if let Value::Instance(instance) = value {
                attribute_refs.push((copy, name.clone(), *instance));
            }
        }
        target.set_attributes(node.attributes.clone().into());
    }
    if !node.tags.is_empty() {
        target.set_tags(node.tags.clone().into());
    }
    if node.json {
        target.flags |= flags::JSON_MODULE;
    }
    if let Some(source) = &node.source {
        target.cold_mut().script = Some(Box::new(source.clone()));
    }
    if node.solid.is_some() {
        target.set_unmodeled(node.solid.clone());
    }
    target.set_studio_node(node.studio);
    target.flags |= node.studio_flags;
    crate::session::derived::copied_file_mesh(state, reflection, copy, &[K::MeshId, K::TextureId]);
    if node.studio_flags & flags::BUNDLE_ROOT != 0 {
        state.dom.note_unready();
    }
}

/// `root` and its replicated descendants as the client makes them (marked sent), in GetDescendants' order, as an instance
/// entering the containers in a move takes them ([`enter_new`]): what the client already has a copy of below it is left out,
/// listed in `known` with its parent (it comes back after the tree), as is what a later move of the batch brings under it;
/// a root out of the containers again by the batch's end takes its whole subtree
fn tree_of(state: &mut State, reflection: &Reflection, filter: &Filter, root: InstanceId, whole: &mut FxHashSet<InstanceId>, pending: &Pending, known: &mut Vec<(InstanceId, InstanceId)>) -> Vec<Node> {
    let flagged = state.dom.at(root).flags & flags::REPLICATED != 0;
    let mut nodes: Vec<Node> = Vec::new();
    let mut stack: Vec<(InstanceId, Option<u32>)> = vec![(root, None)];
    while let Some((id, parent)) = stack.pop() {
        let instance = state.dom.at(id);
        if id != root && !goes_along(state, reflection, filter, id, flagged, pending) {
            continue;
        }
        if id != root && instance.flags & flags::SENT != 0 {
            if let Some(index) = parent {
                known.push((id, nodes[index as usize].id));
            }
            continue;
        }
        let node = node_of(state, reflection, filter, id, parent);
        let index = nodes.len() as u32;
        nodes.push(node);
        stack.extend(instance.children.iter().rev().map(|&child| (child, Some(index))));
        let target = state.dom.at_mut(id);
        target.flags |= flags::SENT;
        target.flags &= !flags::STALE;
        whole.insert(id);
    }
    nodes
}

/// A replication message at the client's receive point: through the engine's setters, so its events queue as for a
/// script's change (deferred: they run at the legacy step's flush)
/// A run of the server's Destroy messages, in the order they came: the server's own order of the tree it destroyed (an instance,
/// then each child's subtree in turn). Each copy is destroyed in that order, leaving out the copies the run names later, so a copy
/// the client had moved out of the tree goes in its server place, between its server siblings, and not after what is still in the
/// copy of its old parent: an unmodified Studio 0.751 play test's client fires Destroying so (three sessions: recording
/// parity-loopback/replication_client_moved). What the client made inside a copy goes with it, as before.
pub(super) fn destroy_run(lua: &Lua, client: &Rc<Engine>, endpoint: &Rc<Endpoint>, ids: &[InstanceId]) -> LuaResult<()> {
    if let [id] = ids {
        return apply(lua, client, endpoint, Msg::Destroy { id: *id });
    }
    // (an import kept for a copy whose tree never arrived goes with it)
    {
        let mut deferred = endpoint.bridge.deferred.borrow_mut();
        if !deferred.is_empty() {
            for id in ids {
                deferred.remove(id);
            }
        }
    }
    let copies: Vec<InstanceId> = ids
        .iter()
        .filter_map(|&id| {
            let copy = super::lazy::to_client(client, endpoint, id)?;
            let state = client.state.borrow();
            state.dom.get(copy).filter(|instance| instance.flags & flags::DESTROYED == 0).map(|_| copy)
        })
        .collect();
    let later: rustc_hash::FxHashSet<InstanceId> = copies.iter().copied().collect();
    for copy in copies {
        if client.state.borrow().dom.at(copy).has(flags::DESTROYED) {
            continue;
        }
        endpoint.bridge.release(&mut client.state.borrow_mut().dom, copy);
        let _ = crate::session::lua::instance::destroy_leaving(lua, client, copy, Some(&later));
    }
    Ok(())
}

pub fn apply(lua: &Lua, client: &Rc<Engine>, endpoint: &Rc<Endpoint>, message: Msg) -> LuaResult<()> {
    let bridge = &endpoint.bridge;
    // (the server's Studio-only instances are paired as they are met: lazy.rs)
    let map = |id: InstanceId| super::lazy::to_client(client, endpoint, id);
    let live = |id: InstanceId| -> Option<InstanceId> {
        let copy = map(id)?;
        let state = client.state.borrow();
        state.dom.get(copy).filter(|instance| instance.flags & flags::DESTROYED == 0).map(|_| copy)
    };
    match message {
        Msg::Tree { parent, mut nodes, groups } => {
            let Some(parent) = live(parent) else { return Ok(()) };
            let reflection = &client.reflection;
            let mut made: Vec<InstanceId> = Vec::with_capacity(nodes.len());
            let mut refs: Vec<(InstanceId, NameId, InstanceId)> = Vec::new();
            let mut attribute_refs: Vec<(InstanceId, Str, InstanceId)> = Vec::new();
            {
                let mut state = client.state.borrow_mut();
                let mut ids = bridge.ids.borrow_mut();
                let images = client.gui.image_copies.borrow();
                for node in nodes.iter_mut() {
                    let copy = core::create(&mut state, reflection, node.class);
                    // (the server's values in name order, as Clone gives a copy its vector; instance values once every copy is
                    // made)
                    fill_copy(&mut state, reflection, copy, node, (&mut refs, &mut attribute_refs));
                    if let Some(images) = images.as_ref() {
                        images(&state, &[(node.id, copy)]);
                    }
                    state.dom.refresh_name(reflection, copy);
                    if let Some(index) = node.parent {
                        state.dom.attach(copy, made[index as usize]);
                    }
                    ids.pair(node.id, copy);
                    made.push(copy);
                }
                for (node, &copy) in nodes.iter().zip(&made) {
                    for tag in &node.tags {
                        crate::session::services::tag_added(&mut state, copy, tag);
                    }
                    // (a copy of an instance where bundles wait: the client's look has the server import them)
                    #[cfg(feature = "bundles")]
                    if !node.waits.is_empty() {
                        state.project.model_assets.set_remote(copy, Some(node.waits.clone()));
                    }
                }
            }
            // instance values, every copy made (one the client makes of the snapshot is paired now: nothing borrowed)
            for (copy, name, target) in refs {
                let found = map(target);
                store_ref(&mut client.state.borrow_mut(), copy, name, target, found);
            }
            for (copy, name, target) in attribute_refs {
                let target = map(target);
                set_attribute_ref(&mut client.state.borrow_mut(), copy, &name, target);
            }
            // the own collision groups of the WorldModels in it, before it enters: its parts take their ids from them then
            for (index, snapshot) in groups {
                if let Some(&copy) = made.get(index as usize) {
                    crate::session::services::physics::apply_model_snapshot(client, copy, snapshot);
                }
            }
            // what the server imported at an instance of the tree after the tree was sealed: in the tree before it enters, as
            // the bundle was in place (lazy.rs bundle_imported)
            let deferred: Vec<(InstanceId, super::bridge::Deferred)> = {
                let mut deferred = bridge.deferred.borrow_mut();
                if deferred.is_empty() {
                    Vec::new()
                } else {
                    nodes.iter().zip(&made).filter_map(|(node, &copy)| deferred.remove(&node.id).map(|taken| (copy, taken))).collect()
                }
            };
            for (copy, taken) in deferred {
                take_deferred(client, bridge, copy, taken);
            }
            // the tree enters at once: its DescendantAdded, ChildAdded, the tagged instances' added signals
            if let Some(&root) = made.first() {
                crate::session::services::audio::copied(&mut client.state.borrow_mut(), &made);
                crate::session::world::sound::copied(&mut client.state.borrow_mut(), &made);
                let _ = crate::session::lua::instance::set_parent(client, root, Some(parent));
            }
            resolve(client, nodes.iter().map(|node| node.id).zip(made.iter().copied()));
        }
        Msg::Detach { id } => {
            let Some(copy) = live(id) else { return Ok(()) };
            let children: Vec<InstanceId> = {
                let state = client.state.borrow();
                let ids = bridge.ids.borrow();
                state.dom.children_of(copy).iter().copied().filter(|&child| ids.to_server.get(child).is_some()).collect()
            };
            for child in children {
                bridge.hold(&mut client.state.borrow_mut().dom, child);
                let _ = crate::session::lua::instance::set_parent(client, child, None);
            }
        }
        Msg::Parent { id, parent } => {
            let Some(copy) = live(id) else { return Ok(()) };
            let left = parent.is_none();
            let parent = parent.and_then(live);
            // (a copy the server took out of the containers stays the server's instance: kept while it is out)
            {
                let mut state = client.state.borrow_mut();
                if parent.is_none() {
                    if left {
                        crate::session::world::ownership::taken_out(&mut state, &bridge.ids.borrow(), &endpoint.lazy.borrow(), copy);
                    }
                    bridge.hold(&mut state.dom, copy);
                } else {
                    bridge.release(&mut state.dom, copy);
                }
            }
            let _ = crate::session::lua::instance::set_parent(client, copy, parent);
        }
        // (a copy the client has destroyed meanwhile still leads to the seats it took out before)
        Msg::SeatsBack { id, node } => {
            if let Some(copy) = map(id) { take_seats_back(client, endpoint, copy, node) }
        }
        Msg::Attr { id, name, value } => {
            let Some(copy) = live(id) else { return Ok(()) };
            // The dated sample owns predicted attributes. A second, undated write would overwrite newer predictions.
            if crate::startup::services::prediction::predicts(client, copy) {
                return Ok(());
            }
            let value = match value {
                Value::Instance(target) => attribute_ref(map(target)),
                other => other,
            };
            let mut state = client.state.borrow_mut();
            core::set_attribute(&mut state, &client.reflection, copy, name, value);
        }
        Msg::Attributes { id, attributes } => {
            let Some(copy) = live(id) else { return Ok(()) };
            let attributes: crate::session::dom::Attributes = attributes
                .into_iter()
                .map(|(name, value)| {
                    let value = match value {
                        Value::Instance(target) => attribute_ref(map(target)),
                        other => other,
                    };
                    (name, value)
                })
                .collect::<Vec<_>>()
                .into();
            let mut state = client.state.borrow_mut();
            if let Some(instance) = state.dom.get_mut(copy) {
                instance.set_attributes(attributes);
                // (a rule's or a sheet's tokens: its sheet restyles)
                crate::session::styles::attribute_changed(&mut state, copy);
            }
        }
        Msg::Tag { id, tag, added } => {
            let Some(copy) = live(id) else { return Ok(()) };
            let mut state = client.state.borrow_mut();
            if added {
                core::add_tag(&mut state, copy, tag);
            } else {
                core::remove_tag(&mut state, copy, &tag);
            }
        }
        Msg::Destroy { id } => {
            // (an import kept for a copy whose tree never arrived goes with it)
            {
                let mut deferred = bridge.deferred.borrow_mut();
                if !deferred.is_empty() {
                    deferred.remove(&id);
                }
            }
            let Some(copy) = live(id) else { return Ok(()) };
            bridge.release(&mut client.state.borrow_mut().dom, copy);
            let _ = crate::session::lua::instance::destroy(lua, client, copy);
        }
        Msg::CollisionGroups(snapshot) => {
            crate::session::services::physics::apply_snapshot(client, *snapshot);
        }
        Msg::Terrain(changes) => client.state.borrow_mut().terrain.receive(&changes),
        Msg::Mesh { id, binding, .. } => {
            if let Some(copy) = live(id) { crate::session::meshes_collision::receive(&mut client.state.borrow_mut(), copy, binding); }
        }
        Msg::WorldGroups { id, snapshot } => {
            let Some(copy) = live(id) else { return Ok(()) };
            crate::session::services::physics::apply_model_snapshot(client, copy, *snapshot);
        }
        Msg::Fire { id, name, values, alone } => {
            if super::regions::told(client, endpoint, name, &values) || crate::session::services::players::loaded_on_spawn(client, name) {
                return Ok(());
            }
            let Some(copy) = live(id) else { return Ok(()) };
            let mut state = client.state.borrow_mut();
            // (a Sound's Played, Paused or Stopped says what its copy's next start or stop is, for a recording's sound log)
            crate::session::world::sound::replicated_event(client, &mut state, copy, name, alone);
            crate::session::instance::fire_event(&mut state, copy, name, values);
        }
        Msg::Import { id, import } => take_import(client, endpoint, id, *import),
        // (a client takes every Prop in runs before this: apply_props_owned_slice, apply_props_shared_owned_slice)
        Msg::Prop { .. } | Msg::Event { .. } | Msg::Invoke { .. } | Msg::Return { .. } | Msg::Track(_) | Msg::Tool { .. } | Msg::Sound { .. } | Msg::Physics(_) | Msg::Camera(_) => {}
    }
    Ok(())
}

// A predicted property uses its dated confirmation. Applying the same write again at
// frame delivery would overwrite later predictions, including after a matching step.
#[inline]
fn apply_property(client: &Engine, state: &mut State, hooks: &crate::session::Hooks, copy: InstanceId, name: NameId, value: (Value, Option<InstanceId>), told: Told) {
    if crate::startup::services::prediction::predicts_property(client, copy, name)
        && state.dom.is_descendant_of(copy, client.world().game)
    {
        return;
    }
    write_prop(state, &client.reflection, hooks, copy, name, value, told);
}

/// Applies a contiguous run of owned `Msg::Prop` messages from a slice while holding `bridge.ids`, `client.hooks` and `client.state` once
pub(super) fn apply_props_owned_slice(client: &Rc<Engine>, endpoint: &Rc<Endpoint>, messages: &mut [Msg], mut i: usize) -> usize {
    let bridge = &endpoint.bridge;
    let mut ids = bridge.ids.borrow();
    let mut hooks = client.hooks.borrow();
    let mut state = client.state.borrow_mut();
    while i < messages.len() {
        let Msg::Prop { id, name, value, told } = &mut messages[i] else { break };
        let (id, name, told) = (*id, *name, *told);
        let value = std::mem::replace(value, Value::Nil);
        i += 1;
        if let Some((found_copy, value)) = try_apply_prop_owned(client, &ids, &hooks, &mut state, id, name, value, told) {
            drop((state, hooks, ids));
            let copy = found_copy.or_else(|| super::lazy::to_client(client, endpoint, id));
            let value = received(client, endpoint, value);
            ids = bridge.ids.borrow();
            hooks = client.hooks.borrow();
            state = client.state.borrow_mut();
            if let Some(copy) = copy
                && state.dom.get(copy).is_some_and(|instance| instance.flags & flags::DESTROYED == 0)
            {
                apply_property(client, &mut state, &hooks, copy, name, value, told);
            }
        }
    }
    i
}

/// Applies a contiguous run of owned `Msg::Prop` messages for `bit` from a shared slice while holding `bridge.ids`, `client.hooks` and `client.state` once
pub(super) fn apply_props_shared_owned_slice(client: &Rc<Engine>, endpoint: &Rc<Endpoint>, list: &mut [(u64, Msg)], bit: u64, mut i: usize) -> usize {
    let bridge = &endpoint.bridge;
    let mut ids = bridge.ids.borrow();
    let mut hooks = client.hooks.borrow();
    let mut state = client.state.borrow_mut();
    while i < list.len() {
        if list[i].0 & bit == 0 {
            i += 1;
            continue;
        }
        let Msg::Prop { id, name, value, told } = &mut list[i].1 else { break };
        let (id, name, told) = (*id, *name, *told);
        let value = std::mem::replace(value, Value::Nil);
        i += 1;
        if let Some((found_copy, value)) = try_apply_prop_owned(client, &ids, &hooks, &mut state, id, name, value, told) {
            drop((state, hooks, ids));
            let copy = found_copy.or_else(|| super::lazy::to_client(client, endpoint, id));
            let value = received(client, endpoint, value);
            ids = bridge.ids.borrow();
            hooks = client.hooks.borrow();
            state = client.state.borrow_mut();
            if let Some(copy) = copy
                && state.dom.get(copy).is_some_and(|instance| instance.flags & flags::DESTROYED == 0)
            {
                apply_property(client, &mut state, &hooks, copy, name, value, told);
            }
        }
    }
    i
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn try_apply_prop_owned(
    client: &Engine,
    ids: &super::bridge::Ids,
    hooks: &crate::session::Hooks,
    state: &mut State,
    id: InstanceId,
    name: NameId,
    value: Value,
    told: Told,
) -> Option<(Option<InstanceId>, Value)> {
    let Some(copy) = ids.to_client.get(id) else {
        return Some((None, value));
    };
    if state.dom.get(copy).is_none_or(|instance| instance.flags & flags::DESTROYED != 0) {
        return None;
    }
    let value = match value {
        Value::Instance(target) => match ids.to_client.get(target) {
            Some(mapped) => Value::Instance(mapped),
            None => return Some((Some(copy), Value::Instance(target))),
        },
        other => other,
    };
    apply_property(client, state, hooks, copy, name, (value, None), told);
    None
}

/// Applies a contiguous run of shared `&Msg::Prop` messages for `bit` from a slice while holding `bridge.ids`, `client.hooks` and `client.state` once
pub(super) fn apply_props_shared_ref_slice(client: &Rc<Engine>, endpoint: &Rc<Endpoint>, list: &[(u64, Msg)], bit: u64, mut i: usize) -> usize {
    let bridge = &endpoint.bridge;
    let mut ids = bridge.ids.borrow();
    let mut hooks = client.hooks.borrow();
    let mut state = client.state.borrow_mut();
    while i < list.len() {
        let (mask, ref msg) = list[i];
        if mask & bit == 0 {
            i += 1;
            continue;
        }
        let &Msg::Prop { id, name, ref value, told } = msg else { break };
        i += 1;
        let copy = match ids.to_client.get(id) {
            Some(copy) => copy,
            None => {
                drop((state, hooks, ids));
                let found = super::lazy::to_client(client, endpoint, id);
                let value = received(client, endpoint, value.clone());
                ids = bridge.ids.borrow();
                hooks = client.hooks.borrow();
                state = client.state.borrow_mut();
                if let Some(copy) = found
                    && state.dom.get(copy).is_some_and(|instance| instance.flags & flags::DESTROYED == 0)
                {
                    apply_property(client, &mut state, &hooks, copy, name, value, told);
                }
                continue;
            }
        };
        if state.dom.get(copy).is_none_or(|instance| instance.flags & flags::DESTROYED != 0) {
            continue;
        }
        let value = match value {
            Value::Instance(target) => match ids.to_client.get(*target) {
                Some(mapped) => (Value::Instance(mapped), None),
                None => {
                    drop((state, hooks, ids));
                    let mapped = received(client, endpoint, Value::Instance(*target));
                    ids = bridge.ids.borrow();
                    hooks = client.hooks.borrow();
                    state = client.state.borrow_mut();
                    if state.dom.get(copy).is_none_or(|instance| instance.flags & flags::DESTROYED != 0) {
                        continue;
                    }
                    mapped
                }
            },
            other => (other.clone(), None),
        };
        apply_property(client, &mut state, &hooks, copy, name, value, told);
    }
    i
}

/// [`apply`] from a shared `&Msg` (avoids cloning `Msg::Tree`, `Msg::Prop` and other messages for each client of a session)
pub(super) fn apply_ref(lua: &Lua, client: &Rc<Engine>, endpoint: &Rc<Endpoint>, message: &Msg) -> LuaResult<()> {
    let bridge = &endpoint.bridge;
    let map = |id: InstanceId| super::lazy::to_client(client, endpoint, id);
    let live = |id: InstanceId| -> Option<InstanceId> {
        let copy = map(id)?;
        let state = client.state.borrow();
        state.dom.get(copy).filter(|instance| instance.flags & flags::DESTROYED == 0).map(|_| copy)
    };
    match message {
        Msg::Tree { parent, nodes, groups } => {
            let Some(parent) = live(*parent) else { return Ok(()) };
            let reflection = &client.reflection;
            let mut made: Vec<InstanceId> = Vec::with_capacity(nodes.len());
            let mut refs: Vec<(InstanceId, NameId, InstanceId)> = Vec::new();
            let mut attribute_refs: Vec<(InstanceId, Str, InstanceId)> = Vec::new();
            {
                let mut state = client.state.borrow_mut();
                let mut ids = bridge.ids.borrow_mut();
                let images = client.gui.image_copies.borrow();
                for node in nodes {
                    let copy = core::create(&mut state, reflection, node.class);
                    fill_copy_ref(&mut state, reflection, copy, node, (&mut refs, &mut attribute_refs));
                    if let Some(images) = images.as_ref() {
                        images(&state, &[(node.id, copy)]);
                    }
                    state.dom.refresh_name(reflection, copy);
                    if let Some(index) = node.parent {
                        state.dom.attach(copy, made[index as usize]);
                    }
                    ids.pair(node.id, copy);
                    made.push(copy);
                }
                for (node, &copy) in nodes.iter().zip(&made) {
                    for tag in &node.tags {
                        crate::session::services::tag_added(&mut state, copy, tag);
                    }
                    #[cfg(feature = "bundles")]
                    if !node.waits.is_empty() {
                        state.project.model_assets.set_remote(copy, Some(node.waits.clone()));
                    }
                }
            }
            for (copy, name, target) in refs {
                let found = map(target);
                store_ref(&mut client.state.borrow_mut(), copy, name, target, found);
            }
            for (copy, name, target) in attribute_refs {
                let target = map(target);
                set_attribute_ref(&mut client.state.borrow_mut(), copy, &name, target);
            }
            for (index, snapshot) in groups {
                if let Some(&copy) = made.get(*index as usize) {
                    crate::session::services::physics::apply_model_snapshot(client, copy, snapshot.clone());
                }
            }
            let deferred: Vec<(InstanceId, super::bridge::Deferred)> = {
                let mut deferred = bridge.deferred.borrow_mut();
                if deferred.is_empty() {
                    Vec::new()
                } else {
                    nodes.iter().zip(&made).filter_map(|(node, &copy)| deferred.remove(&node.id).map(|taken| (copy, taken))).collect()
                }
            };
            for (copy, taken) in deferred {
                take_deferred(client, bridge, copy, taken);
            }
            if let Some(&root) = made.first() {
                crate::session::services::audio::copied(&mut client.state.borrow_mut(), &made);
                crate::session::world::sound::copied(&mut client.state.borrow_mut(), &made);
                let _ = crate::session::lua::instance::set_parent(client, root, Some(parent));
            }
            resolve(client, nodes.iter().map(|node| node.id).zip(made.iter().copied()));
        }
        &Msg::Detach { id } => {
            let Some(copy) = live(id) else { return Ok(()) };
            let children: Vec<InstanceId> = {
                let state = client.state.borrow();
                let ids = bridge.ids.borrow();
                state.dom.children_of(copy).iter().copied().filter(|&child| ids.to_server.get(child).is_some()).collect()
            };
            for child in children {
                bridge.hold(&mut client.state.borrow_mut().dom, child);
                let _ = crate::session::lua::instance::set_parent(client, child, None);
            }
        }
        &Msg::Parent { id, parent } => {
            let Some(copy) = live(id) else { return Ok(()) };
            let left = parent.is_none();
            let parent = parent.and_then(live);
            {
                let mut state = client.state.borrow_mut();
                if parent.is_none() {
                    if left {
                        crate::session::world::ownership::taken_out(&mut state, &bridge.ids.borrow(), &endpoint.lazy.borrow(), copy);
                    }
                    bridge.hold(&mut state.dom, copy);
                } else {
                    bridge.release(&mut state.dom, copy);
                }
            }
            let _ = crate::session::lua::instance::set_parent(client, copy, parent);
        }
        Msg::Prop { id, name, value, told } => {
            let Some(copy) = live(*id) else { return Ok(()) };
            let value = received(client, endpoint, value.clone());
            let hooks = client.hooks.borrow();
            let mut state = client.state.borrow_mut();
            apply_property(client, &mut state, &hooks, copy, *name, value, *told);
        }
        &Msg::SeatsBack { id, node } => {
            if let Some(copy) = map(id) { take_seats_back(client, endpoint, copy, node) }
        }
        Msg::Attr { id, name, value } => {
            let Some(copy) = live(*id) else { return Ok(()) };
            // The dated sample owns predicted attributes. A second, undated write would overwrite newer predictions.
            if crate::startup::services::prediction::predicts(client, copy) {
                return Ok(());
            }
            let value = match value {
                Value::Instance(target) => attribute_ref(map(*target)),
                other => other.clone(),
            };
            let mut state = client.state.borrow_mut();
            core::set_attribute(&mut state, &client.reflection, copy, name.clone(), value);
        }
        Msg::Attributes { id, attributes } => {
            let Some(copy) = live(*id) else { return Ok(()) };
            let attributes: crate::session::dom::Attributes = attributes
                .iter()
                .map(|(name, value)| {
                    let value = match value {
                        Value::Instance(target) => attribute_ref(map(*target)),
                        other => other.clone(),
                    };
                    (name.clone(), value)
                })
                .collect::<Vec<_>>()
                .into();
            let mut state = client.state.borrow_mut();
            if let Some(instance) = state.dom.get_mut(copy) {
                instance.set_attributes(attributes);
                // (a rule's or a sheet's tokens: its sheet restyles)
                crate::session::styles::attribute_changed(&mut state, copy);
            }
        }
        Msg::Tag { id, tag, added } => {
            let Some(copy) = live(*id) else { return Ok(()) };
            let mut state = client.state.borrow_mut();
            if *added {
                core::add_tag(&mut state, copy, tag.clone());
            } else {
                core::remove_tag(&mut state, copy, tag);
            }
        }
        &Msg::Destroy { id } => {
            {
                let mut deferred = bridge.deferred.borrow_mut();
                if !deferred.is_empty() {
                    deferred.remove(&id);
                }
            }
            let Some(copy) = live(id) else { return Ok(()) };
            bridge.release(&mut client.state.borrow_mut().dom, copy);
            let _ = crate::session::lua::instance::destroy(lua, client, copy);
        }
        Msg::CollisionGroups(snapshot) => {
            crate::session::services::physics::apply_snapshot(client, (**snapshot).clone());
        }
        Msg::Terrain(changes) => client.state.borrow_mut().terrain.receive(changes),
        Msg::Mesh { id, binding, .. } => {
            if let Some(copy) = live(*id) { crate::session::meshes_collision::receive(&mut client.state.borrow_mut(), copy, binding.clone()); }
        }
        Msg::WorldGroups { id, snapshot } => {
            let Some(copy) = live(*id) else { return Ok(()) };
            crate::session::services::physics::apply_model_snapshot(client, copy, (**snapshot).clone());
        }
        Msg::Fire { id, name, values, alone } => {
            if super::regions::told(client, endpoint, *name, values) || crate::session::services::players::loaded_on_spawn(client, *name) {
                return Ok(());
            }
            let Some(copy) = live(*id) else { return Ok(()) };
            let mut state = client.state.borrow_mut();
            crate::session::world::sound::replicated_event(client, &mut state, copy, *name, *alone);
            crate::session::instance::fire_event(&mut state, copy, *name, values.clone());
        }
        Msg::Import { id, import } => take_import(client, endpoint, *id, (**import).clone()),
        Msg::Event { .. } | Msg::Invoke { .. } | Msg::Return { .. } | Msg::Track(_) | Msg::Tool { .. } | Msg::Sound { .. } | Msg::Physics(_) | Msg::Camera(_) => {}
    }
    Ok(())
}
