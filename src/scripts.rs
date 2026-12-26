//! Scripts a running game starts and stops, as a 0.747 playing client and server do (measured in Roblox sessions, each
//! capture twice and the client and the server alike: tools/parity/probes/script_starts.luau and script_stops.luau, and one-off
//! rounds in docs/engine.md "Script starts and stops").
//!
//! - **Where a script runs.** On a client a LocalScript runs under ReplicatedFirst, the local player's PlayerGui, Backpack and
//!   PlayerScripts, and the local player's character while that is in the DataModel (a respawn's removal of the old character
//!   stops its LocalScripts at once, though Character still names it then: their Heartbeat handlers stop and a later bind of
//!   their action names calls none of their handlers; parity-backlog probe/r-interface-U16, two sessions); a Script whose RunContext is
//!   Client anywhere in the DataModel (StarterGui
//!   and StarterPack too). On a server a Script whose RunContext is Legacy runs under the Workspace, ServerScriptService and a
//!   player's PlayerGui and Backpack; one whose RunContext is Server anywhere in the DataModel (ServerStorage too). Nothing else
//!   runs: a ModuleScript, a LocalScript or Client Script on a server, a Legacy or Server Script on a client.
//! - **A start.** A script starts when it comes to run where it is while it is enabled: a Parent write that takes it (or a tree
//!   holding it) to where it runs, or an Enabled write there. The write loads it (its Source as it is then: a later write of
//!   the Source does not change what that start runs) and queues its start in the deferred queue, right after the script's own
//!   AncestryChanged among the write's events (a tree's scripts in its post-order, its children before itself); the start runs
//!   the script on a thread of its own at its turn (r-engine: [`run_start`]). Moving it between two places it runs changes nothing;
//!   a move out and back before its turn starts it once; a move out, an Enabled false or a Destroy before its turn, none.
//! - **A stop.** A script that runs stops when it leaves where it runs (Parent nil, a move, Destroy) or is disabled. What it had
//!   waiting at that moment never resumes (its waits, threads it spawned, deferred or delayed, a WaitForChild or an event's
//!   Wait, a handler that yielded, threads a module's function made for it): they stay suspended. Its connections' handlers do
//!   not run from then on; an Enabled false disconnects them at the next deferred point, and the other stops each when its
//!   signal next reaches it. The thread that stopped its own script goes on, and what it makes afterwards runs. A restart runs
//!   the script again from the top in a new environment.
//!
//! Which run a thread belongs to is the VM's thread owner tag (patches/luau/30-thread-script-globals.patch), which every thread
//! made from a script's thread inherits; a connection keeps the tag of the thread that made it. r-engine's boot state (the mount, a
//! loopback join's copy, a playing client's PlayerGui copies of StarterGui) is the harness's to start: the starts begin with
//! the run ([`open`]).

use std::rc::Rc;

use mlua::prelude::*;

use crate::{Engine, InstanceId, NameId, State, signal::ConnectionId, value::Value};

#[doc(hidden)]
pub use r_engine_luacore::scripts::in_luacore;
pub(crate) use in_luacore::MovePlan;
use in_luacore::{Names, Need, Pending, Run, Stop, lua_getthreadowner, lua_setthreadowner, names, tagged};
pub use in_luacore::{Scripts, Side, adopt, adopt_if, harness_identity, owner, scripted, set_thread, thread_globals};

/// A stretch of the engine's own boot work (a playing client's PlayerGui copies of StarterGui, a loopback join's copy): the
/// scripts it brings to where they run are the harness's to start, as the mount's are.
pub struct Quiet;

impl Quiet {
    pub fn enter(state: &mut State) -> Quiet {
        state.scripts.quiet += 1;
        Quiet
    }

    pub fn leave(self, state: &mut State) {
        state.scripts.quiet -= 1;
    }
}

/// The run context's side and the names the rules read (services::install)
pub fn install(engine: &Rc<Engine>) {
    let reflection = &engine.reflection;
    let options = &engine.options;
    let side = if options.edit_mode() {
        None
    } else if options.server() {
        Some(Side::Server)
    } else {
        Some(Side::Client)
    };
    let names = names(reflection);
    {
        let mut state = engine.state.borrow_mut();
        state.scripts.side = side;
        state.scripts.names = names;
        if let Some(names) = names {
            state.dom.count_of_class(names.script);
            state.dom.count_of_class(names.local_script);
        }
    }
    let Some(names) = names else { return };
    // An Enabled or Disabled write of a script: a start where it runs, a stop where it ran
    let mut watched = [names.enabled; 2];
    let watched = if let Some(disabled) = names.disabled {
        watched[1] = disabled;
        &watched[..2]
    } else {
        &watched[..1]
    };
    engine.hooks.borrow_mut().add_property_hook_for(watched, Box::new(move |state, id, name| {
        if (name == names.enabled || Some(name) == names.disabled) && state.scripts.watching() {
            enabled_changed(state, id, name, names);
        }
    }));
}

/// The DataModel, the Workspace and the local player, once the DataModel has them (Engine::set_world)
pub fn set_world(state: &mut State, game: InstanceId, workspace: InstanceId, local_player: Option<InstanceId>) {
    let scripts = &mut state.scripts;
    scripts.game = Some(game);
    scripts.workspace = Some(workspace);
    scripts.local_player = local_player;
}

/// The Workspace and the local player, as [`set_world`] gave them
#[doc(hidden)]
pub fn world_of(state: &State) -> (Option<InstanceId>, Option<InstanceId>) {
    (state.scripts.workspace, state.scripts.local_player)
}

/// The run starts (a harness's call, a loopback side's boot): scripts that come to run from now on start, and those that leave
/// stop. What the mount put where scripts run is the harness's to start.
pub fn open(state: &mut State) {
    state.scripts.open = true;
}

fn need(state: &State, names: &Names, side: Side, script: InstanceId) -> Option<Need> {
    let class = state.dom.at(script).class;
    if class == names.local_script {
        return (side == Side::Client).then_some(Need::Local);
    }
    if class != names.script {
        return None;
    }
    let context = state.dom.raw_get(script, names.run_context).and_then(Value::as_enum);
    // (a Plugin Script runs in a plugin alone: a playing client and server start none, in any container)
    if context.is_some() && context == names.plugin {
        return None;
    }
    if context.is_some() && context == names.client {
        (side == Side::Client).then_some(Need::Anywhere)
    } else if context.is_some() && context == names.server {
        (side == Side::Server).then_some(Need::Anywhere)
    } else {
        (side == Side::Server).then_some(Need::Legacy)
    }
}

/// Whether `script` is where it runs on this side. With `above`, as it was before a move of `root` (one of its ancestors or
/// itself) from under the chain `above` (the old parent first, up to its root): the parents below `root` did not change.
fn located(state: &State, script: InstanceId, above: Option<(InstanceId, &[InstanceId])>) -> bool {
    let scripts = &state.scripts;
    let (Some(names), Some(side), Some(game)) = (scripts.names, scripts.side, scripts.game) else { return false };
    let Some(need) = need(state, &names, side, script) else { return false };
    let character = match (need, scripts.local_player) {
        (Need::Local, Some(player)) if state.dom.get(player).is_some() => state.dom.raw_get(player, names.character).and_then(Value::as_instance),
        _ => None,
    };
    // (whether `at`, whose parent is `parent`, is a container the script runs under)
    let runs_under = |at: InstanceId, parent: Option<InstanceId>| -> bool {
        let class = state.dom.at(at).class;
        match need {
            Need::Anywhere => false,
            Need::Local => {
                (Some(class) == names.replicated_first)
                    || Some(at) == character
                    || ((class == names.player_gui || class == names.backpack || class == names.player_scripts)
                        && scripts.local_player.is_some()
                        && parent == scripts.local_player)
            }
            Need::Legacy => {
                Some(at) == scripts.workspace
                    || Some(class) == names.server_script_service
                    || ((class == names.player_gui || class == names.backpack)
                        && parent.is_some_and(|parent| state.dom.at(parent).class == names.player))
            }
        }
    };
    // (the script's ancestors, nearest first, as they are or were: the tree's own up to its root, then the root's chain)
    let (root, chain) = match above {
        Some((root, chain)) => (Some(root), chain),
        None => (None, &[][..]),
    };
    let mut at = if root == Some(script) { chain.first().copied() } else { state.dom.at(script).parent };
    let mut in_chain = root == Some(script);
    let mut index = 0;
    // (a container counts while it is in the DataModel: the local player's old character, taken out by a respawn, stops its
    // LocalScripts though Character still names it at the removal)
    let mut contained = false;
    while let Some(node) = at {
        if node == game {
            return contained || need == Need::Anywhere;
        }
        let parent = if in_chain {
            chain.get(index + 1).copied()
        } else if root == Some(node) {
            chain.first().copied()
        } else {
            state.dom.at(node).parent
        };
        contained = contained || runs_under(node, parent);
        if in_chain {
            index += 1;
        } else if root == Some(node) {
            in_chain = true;
            index = 0;
        }
        at = parent;
    }
    false
}

fn enabled(state: &State, names: &Names, script: InstanceId) -> bool {
    state.dom.boolean(script, names.enabled) != Some(false) && !names.disabled.is_some_and(|name| state.dom.boolean(script, name) == Some(true))
}

fn is_script(state: &State, names: &Names, id: InstanceId) -> bool {
    let class = state.dom.at(id).class;
    class == names.script || class == names.local_script
}

/// Whether `at` (whose parent is `parent`) is a container for this side's container-bound scripts
/// (`Need::Local` on a client, `Need::Legacy` on a server).
#[inline]
fn is_container(
    state: &State,
    names: &Names,
    side: Side,
    character: Option<InstanceId>,
    at: InstanceId,
    parent: Option<InstanceId>,
) -> bool {
    let class = state.dom.at(at).class;
    match side {
        Side::Client => {
            Some(class) == names.replicated_first
                || Some(at) == character
                || ((class == names.player_gui || class == names.backpack || class == names.player_scripts)
                    && state.scripts.local_player.is_some()
                    && parent == state.scripts.local_player)
        }
        Side::Server => {
            Some(at) == state.scripts.workspace
                || Some(class) == names.server_script_service
                || ((class == names.player_gui || class == names.backpack)
                    && parent.is_some_and(|parent| state.dom.at(parent).class == names.player))
        }
    }
}

/// Walks an ancestor chain (nearest first) to check whether it reaches `game` and whether any
/// strict ancestor below `game` is a container for `side`.
#[inline]
fn chain_status(
    state: &State,
    names: &Names,
    side: Side,
    game: InstanceId,
    character: Option<InstanceId>,
    chain: &[InstanceId],
) -> (bool, bool) {
    let mut contained = false;
    for (index, &node) in chain.iter().enumerate() {
        if node == game {
            return (true, contained);
        }
        if !contained {
            let parent = chain.get(index + 1).copied();
            contained = is_container(state, names, side, character, node, parent);
        }
    }
    (false, false)
}

/// Computes the move plan for `root` once per reparent; `None` when no script in `root`'s subtree
/// can change running state (lets `fire_ancestry_changed` skip walking the subtree when there are no
/// `AncestryChanged` listeners).
pub(crate) fn move_plan(
    state: &State,
    root: InstanceId,
    old_chain: &[InstanceId],
    new_chain: &[InstanceId],
) -> Option<MovePlan> {
    let scripts = &state.scripts;
    if !scripts.watching() {
        return None;
    }
    let (Some(names), Some(side), Some(game)) = (scripts.names, scripts.side, scripts.game) else {
        return None;
    };
    let has_local = side == Side::Client && state.dom.tracked_count(names.local_script) > 0;
    let has_script = state.dom.tracked_count(names.script) > 0;
    if !has_local && !has_script {
        return None;
    }
    let root_inst = state.dom.at(root);
    let has_children = !root_inst.children.is_empty();
    let root_is_script = root_inst.class == names.script || (side == Side::Client && root_inst.class == names.local_script);
    if !has_children && !root_is_script {
        return None;
    }
    let character = match (side, scripts.local_player) {
        (Side::Client, Some(player)) if has_local && state.dom.get(player).is_some() => {
            state.dom.raw_get(player, names.character).and_then(Value::as_instance)
        }
        _ => None,
    };
    let (old_in_dm, old_above) = chain_status(state, &names, side, game, character, old_chain);
    let (new_in_dm, new_above) = chain_status(state, &names, side, game, character, new_chain);
    if !old_in_dm && !new_in_dm {
        return None;
    }
    let (old_at_or_above, new_at_or_above) = if has_children {
        let old_root = old_in_dm && (old_above || is_container(state, &names, side, character, root, old_chain.first().copied()));
        let new_root = new_in_dm && (new_above || is_container(state, &names, side, character, root, new_chain.first().copied()));
        (old_root, new_root)
    } else {
        (old_above, new_above)
    };
    let root_can_change = root_is_script && (old_in_dm != new_in_dm || old_above != new_above);
    let desc_can_change = has_children && (old_in_dm != new_in_dm || old_at_or_above != new_at_or_above);
    if !root_can_change && !desc_can_change {
        return None;
    }
    Some(MovePlan {
        names,
        side,
        game,
        character,
        old_in_dm,
        new_in_dm,
        old_above,
        new_above,
        old_at_or_above,
        new_at_or_above,
    })
}

/// Whether any strict ancestor of `node` strictly below `root` is a container for `plan.side`.
#[inline]
fn below_has_container(state: &State, node: InstanceId, root: InstanceId, plan: &MovePlan) -> bool {
    let mut cur = state.dom.at(node).parent;
    while let Some(at) = cur {
        if at == root || at == plan.game {
            return false;
        }
        let parent = state.dom.at(at).parent;
        if is_container(state, &plan.names, plan.side, plan.character, at, parent) {
            return true;
        }
        cur = parent;
    }
    false
}

/// Whether a move of `root` can start or stop a script: one may be in its tree (instance.rs reparent, before it walks the tree)
#[inline]
pub fn watching_move(state: &State, root: InstanceId) -> bool {
    let scripts = &state.scripts;
    if !scripts.watching() {
        return false;
    }
    let (Some(names), Some(side)) = (scripts.names, scripts.side) else { return false };
    let has_any = state.dom.tracked_count(names.script) > 0 || (side == Side::Client && state.dom.tracked_count(names.local_script) > 0);
    if !has_any {
        return false;
    }
    let instance = state.dom.at(root);
    !instance.children.is_empty() || instance.class == names.script || instance.class == names.local_script
}

/// `node` of a tree whose root just moved, using precomputed `plan` from [`move_plan`] (instance.rs
/// `fire_ancestry_changed`: after the node's AncestryChanged, in the tree's post-order).
pub(crate) fn moved_with(state: &mut State, node: InstanceId, root: InstanceId, plan: &MovePlan) {
    if !is_script(state, &plan.names, node) {
        return;
    }
    if state.dom.get(node).is_none() || !enabled(state, &plan.names, node) {
        return;
    }
    let Some(need) = need(state, &plan.names, plan.side, node) else { return };
    let (before, after) = match need {
        Need::Anywhere => (plan.old_in_dm, plan.new_in_dm),
        Need::Local | Need::Legacy => {
            if node == root {
                (plan.old_in_dm && plan.old_above, plan.new_in_dm && plan.new_above)
            } else if plan.old_in_dm == plan.new_in_dm && plan.old_at_or_above == plan.new_at_or_above {
                return;
            } else {
                let need_below = (plan.old_in_dm && !plan.old_at_or_above) || (plan.new_in_dm && !plan.new_at_or_above);
                let below = need_below && below_has_container(state, node, root, plan);
                (plan.old_in_dm && (plan.old_at_or_above || below), plan.new_in_dm && (plan.new_at_or_above || below))
            }
        }
    };
    if after == before {
        return;
    }
    if after {
        start(state, node);
    } else {
        stop(state, node, Stop::Left);
    }
}

/// `node` of a tree whose root just moved from under `old_chain` (instance.rs reparent: after the node's AncestryChanged, in the
/// tree's post-order): a script that came to run starts, one that left stops.
pub fn moved(state: &mut State, node: InstanceId, root: InstanceId, old_chain: &[InstanceId]) {
    let Some(names) = state.scripts.names else { return };
    if !is_script(state, &names, node) {
        return;
    }
    let on = state.dom.get(node).is_some() && enabled(state, &names, node);
    let after = on && located(state, node, None);
    let before = on && located(state, node, Some((root, old_chain)));
    if after == before {
        return;
    }
    if after {
        start(state, node);
    } else {
        stop(state, node, Stop::Left);
    }
}

/// A player's Character became `character` (services/players.rs set_character): on a client, when it is the local player's, the
/// LocalScripts in the model that now run there start, as a 0.747 client starts its character's (a loaded character arrives before
/// its Character change: StarterCharacterScripts' copies run, measured in a session's boot; loopback_tests.rs). A model that is no
/// character's, or one out of the DataModel, starts nothing; one in the character already has started.
pub fn character_changed(state: &mut State, player: InstanceId, character: Option<InstanceId>) {
    let scripts = &state.scripts;
    let (Some(names), Some(Side::Client), Some(local), Some(game), Some(character)) =
        (scripts.names, scripts.side, scripts.local_player, scripts.game, character)
    else {
        return;
    };
    if player != local || !scripts.watching() || state.dom.tracked_count(names.local_script) == 0 || state.dom.get(character).is_none() {
        return;
    }
    // Every strict descendant LocalScript of `character` is located iff `character` is `local`'s
    // current Character and sits in the DataModel; check both once before walking descendants.
    if state.dom.get(local).is_none()
        || state.dom.raw_get(local, names.character).and_then(Value::as_instance) != Some(character)
        || !state.dom.is_descendant_of(character, game)
    {
        return;
    }
    let found = state.dom.descendants_where(character, |instance| instance.class == names.local_script);
    for script in found {
        if enabled(state, &names, script) && !state.scripts.runs.contains_key(&script) {
            start(state, script);
        }
    }
}

fn enabled_changed(state: &mut State, id: InstanceId, name: NameId, names: Names) {
    if state.dom.get(id).is_none() || !is_script(state, &names, id) {
        return;
    }
    let Some(value) = state.dom.boolean(id, name) else { return };
    // (the write changed the value: before it, the other one)
    let now = enabled(state, &names, id);
    let before = if name == names.enabled {
        !value && !names.disabled.is_some_and(|disabled| state.dom.boolean(id, disabled) == Some(true))
    } else {
        state.dom.boolean(id, names.enabled) != Some(false) && value
    };
    if now == before || !located(state, id, None) {
        return;
    }
    if now {
        start(state, id);
    } else {
        stop(state, id, Stop::Disabled);
    }
}

/// Queues `script`'s start (a write took it to where it runs): its Source as it is now, the write's price
fn start(state: &mut State, script: InstanceId) {
    if state.scripts.quiet > 0 {
        return;
    }
    if state.scripts.runs.contains_key(&script) {
        return;
    }
    let key = state.scripts.tag();
    let source = state.dom.at(script).source().cloned();
    state.scripts.pending.insert(key, Pending { script, source });
    state.scripts.runs.insert(script, Run::Pending(key));
    state.sched.defer(crate::scheduler::JobTarget::Start(key), Vec::new());
    // (the write loads the script: a client's price, beyond the write's own: cost.rs SCRIPT_START_QUEUED)
    let price = crate::cost::SCRIPT_START_QUEUED[usize::from(state.scripts.side == Some(Side::Server))];
    state.sched.charge(price);
    crate::boundary::add_cost(price);
}

/// `script` no longer runs where it is: its queued start is dropped, or its run stops
fn stop(state: &mut State, script: InstanceId, why: Stop) {
    let Some(run) = state.scripts.runs.remove(&script) else { return };
    match run {
        Run::Pending(key) => {
            state.scripts.pending.remove(&key);
        }
        Run::Running(owner) => retire(state, owner, why),
    }
}

/// A run stops: its owner tag retires (its threads waiting never resume, its handlers never run), the threads running now that
/// are its keep going under a tag of their own, and an Enabled false disconnects its connections at the next deferred point.
fn retire(state: &mut State, owner: u32, why: Stop) {
    state.scripts.live.remove(&owner);
    state.scripts.retired.insert(owner);
    let survivor = state.scripts.tag();
    state.sched.visit_resuming(&mut |thread| {
        // SAFETY: a thread the scheduler is resuming now (on its resume stack): alive, its fields readable and writable
        unsafe {
            if lua_getthreadowner(thread) == owner {
                lua_setthreadowner(thread, survivor);
            }
        }
    });
    let connections = state.scripts.connections.remove(&owner).unwrap_or_default();
    let live = connections.iter().filter(|&&connection| state.signals.owner(connection) == Some(owner)).count();
    let price = crate::cost::script_stopped(live, state.scripts.side == Some(Side::Server));
    state.sched.charge(price);
    crate::boundary::add_cost(price);
    if why == Stop::Disabled && live > 0 {
        let key = state.scripts.tag();
        state.scripts.connections.insert(key, connections);
        state.sched.defer(crate::scheduler::JobTarget::DisconnectRun(key), Vec::new());
    }
}

/// JobTarget::DisconnectRun: the connections a run that an Enabled false stopped had made
pub fn disconnect_run(state: &mut State, key: u32) {
    let Some(connections) = state.scripts.connections.remove(&key) else { return };
    for connection in connections {
        if state.signals.owner(connection).is_some_and(|owner| state.scripts.retired(owner)) {
            state.signals.disconnect(connection);
        }
    }
}

/// A connection a script's thread made: it keeps the thread's owner tag (lua/types.rs connect)
pub fn connected(lua: &Lua, state: &mut State, connection: ConnectionId) {
    if !state.scripts.any_run() || connection == ConnectionId::DISCONNECTED {
        return;
    }
    // SAFETY: the running thread of `lua`
    let owner = unsafe { lua_getthreadowner(lua.state()) };
    if owner == 0 {
        return;
    }
    state.signals.set_owner(connection, owner);
    if state.scripts.live.contains(&owner) {
        let signals = &state.signals;
        let list = state.scripts.connections.entry(owner).or_default();
        // (a script that connects and disconnects for ever keeps a list of what still holds its tag)
        if list.len() >= 64 && list.len().is_power_of_two() {
            list.retain(|&kept| signals.owner(kept) == Some(owner));
        }
        list.push(connection);
    }
}

/// A handler of `connection` is to run: false when its connection is a stopped run's, which it disconnects (scheduler.rs
/// run_job, instance.rs fire_immediate)
pub fn handler_may_run(state: &mut State, connection: ConnectionId) -> bool {
    if state.scripts.retired.is_empty() {
        return true;
    }
    match state.signals.owner(connection) {
        Some(owner) if state.scripts.retired(owner) => {
            state.signals.disconnect(connection);
            false
        }
        _ => true,
    }
}

/// The owner tag bit of the harness's threads in a run that gives the harness's own code an identity of its own (`--identity 4`,
/// Options::identity; record/run.rs; lua/vms.rs keeps the tag's context bits). No script's run has it, so they never stop; the
/// threads they make and the handlers they connect take it as a run's do (measured: what code at identity 4 spawns, defers, delays
/// and wraps, and its handlers whoever fires them, keep identity 4), and so does a module's chunk they require (lua/vms.rs
/// chunk_owner). A script's run takes its own (a game script's identity, measured likewise: tools/parity/probes/identity_four.luau).
pub use crate::lua::vms::HARNESS;

/// The thread that made `connection`, when its handler threads are to take its tag and globals
pub fn maker(engine: &Engine, connection: ConnectionId) -> Option<LuaThread> {
    if !tagged() {
        return None;
    }
    engine.state.borrow().signals.connector(connection)
}

/// Whether the scheduler may resume `thread`: not when it is a stopped run's (scheduler.rs resume_core)
#[inline]
pub fn may_resume(state: &State, thread: &LuaThread) -> bool {
    state.scripts.retired.is_empty() || !state.scripts.retired(owner(thread))
}

/// A start the engine queues (a loopback client's boot at its load: the place's scripts outside ReplicatedFirst), in the deferred
/// queue as a write queues one, the Source read at its turn; no write pays for it. A script that no longer runs where it is (one
/// a ReplicatedFirst script moved or disabled as it started) is left.
pub fn queue_start(state: &mut State, script: InstanceId) {
    let Some(names) = state.scripts.names else { return };
    if state.scripts.runs.contains_key(&script) || state.dom.get(script).is_none() || !enabled(state, &names, script) || !located(state, script, None) {
        return;
    }
    let key = state.scripts.tag();
    state.scripts.pending.insert(key, Pending { script, source: None });
    state.scripts.runs.insert(script, Run::Pending(key));
    state.sched.defer(crate::scheduler::JobTarget::Start(key), Vec::new());
}
