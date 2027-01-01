//! The loopback run context (`--run-context loopback`): a server and its client in one process, as one play session's two
//! sides. Two engines, two DataModels, two Luau VMs, one thread: each frame the server steps, then the client, with the
//! same `dt`. The client's DataModel is built by replication from the server's (replicate.rs): at the join a copy of the
//! replicated containers, then every change the server makes there, in one ordered stream with the remote traffic
//! (bridge.rs, remotes.rs, wire.rs). Of what the client does to instances, only its own tools' moves and grips reach the server
//! (services/tools.rs).
//!
//! The link lives in the client engine ([`Engine::peer`]): a host that steps the client steps the pair, with no change
//! (`r-engine run` / `record`, r-interface's renders and sessions). Each side keeps its own rules: the server's are a server run's
//! (`RunContext::Server`, server.luau), the client's a client run's.
//!
//! A session of several clients (a `--client-profile` roster, [`Options::roster`]): the first client's link holds the server
//! and the others, each a client of its own (its engine, DataModel and VM) with a bridge of its own to the server. They join
//! together, in roster order; each frame the server steps, then each client in roster order. The server reads its frame's
//! changes once and each client takes those in its view (replicate.rs `route`). A roster entry with a `joinAt` joins later, the
//! session in progress, at the end of the server's frame that reaches that time ([`join_late`]).
//!
//! Measured in a play session's two sides (Studio 0.747, a headless session of two processes, tools/parity/probes/loopback; docs/engine.md,
//! Log 2026-11-19): what one side sends during a frame reaches the other at the start of its next frame (an event echoed by
//! the other side comes back at the start of the sender's next frame), at the receive point, after the legacy wait()
//! resumptions and before PreAnimation ([`receive`], called by the scheduler).

pub mod bridge {
    pub use r_engine_engine::loopback::bridge::*;
    #[doc(hidden)]
    pub mod in_sync;
    #[allow(unused_imports)]
    pub(crate) use crate::session::loopback::bridge::in_sync::own_hash_ids;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::loopback::bridge::in_kinds::client_latency;
}
pub mod lazy {
    pub use r_engine_engine::dispatch::loopback::lazy::*;
    #[doc(hidden)]
    pub mod in_sync;
    #[allow(unused_imports)]
    pub(crate) use crate::session::loopback::lazy::in_sync::exchange;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::loopback::in_engine::Endpoint;
}
pub use r_engine_sync::transport::loopback::remotes;
pub mod replicate;
#[doc(hidden)]
pub mod regions;
#[doc(hidden)]
pub mod sendable {
    pub use r_engine_kinds::loopback::sendable::*;
    #[doc(hidden)]
    pub mod in_sync;
    pub use r_engine_engine::loopback::sendable::in_engine::Making;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::loopback::sendable::in_engine::{SNode, SMsg};
}
pub mod thread {
    pub use r_engine_engine::loopback::thread::*;
}
pub use r_engine_sync::loopback::wire;

use std::{cell::RefCell, rc::Rc};

use crate::luau::prelude::*;

use crate::session::{Emulator, Engine, InstanceId, Options, RunContext, instance as core};

pub use bridge::Bridge;

#[doc(hidden)]
pub use r_engine_kinds::loopback::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::loopback::in_engine;
#[doc(hidden)]
pub use r_engine_engine::dispatch::loopback::in_services;
#[doc(hidden)]
pub use crate::startup::loopback::in_motion;
pub(crate) mod in_sync;
pub use in_kinds::{ServerTimes, Side};
use in_engine::{FromServer, closed_by_client, server_gives, server_takes};
pub use in_engine::{Endpoint, LateStart, Link, Server, release};
#[doc(hidden)]
pub use in_services::EngineInServices;
use crate::session::emulator::in_motion::EmulatorInMotion as _;
use crate::session::loopback::in_sync::LinkInSync as _;
use crate::startup::services::prediction::split;

unsafe extern "C" {
    /// The vendored Luau's (ltable.cpp, patches/luau/41-own-hash-ids.patch)
    fn lua_ownhashids(on: std::ffi::c_int);
}

/// A pair that steps ahead (R_ENGINE_LOOPBACK_CLIENT_LATENCY above one frame): the VMs this thread makes and runs from now on hand out
/// the ids their tables' object keys hash by per VM, when a key is set (ltable.cpp), so the order `pairs` visits a table keyed by
/// objects (tables, functions, connections) is the same whether the pair's two VMs share a thread or the server steps on one of its
/// own (R_ENGINE_LOOPBACK_THREADS=1). Any other run: the thread's one counter, as before. R_ENGINE_LOOPBACK_OWN_HASH_IDS=0 turns it
/// off. Set before a pair's VMs are made ([`start_server`], [`start_threaded`]).
fn own_hash_ids() {
    // SAFETY: a thread-local switch of the vendored Luau's tables
    unsafe { lua_ownhashids(std::ffi::c_int::from(bridge::own_hash_ids())) };
}

/// The MicroProfiler's scope of the server's step, in the lane of the thread it steps on
const SERVER_STEP: &str = "Server step";

/// How a loopback run is set up.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// Frames each way ([`Bridge::latency`]); 1 by default, the measured minimum
    pub latency: u32,
    /// A recording samples the server's world (`--record-side server`), not the client's
    pub record_server: bool,
    /// Each side shows a body the other side owns some frames late (`--receive-buffer`, world/ownership.rs); off by default
    pub receive_buffer: bool,
}

impl Default for Spec {
    fn default() -> Self {
        Spec { latency: 1, record_server: false, receive_buffer: false }
    }
}

/// The options of one side of a loopback run made from `options` (whose run context is [`RunContext::Loopback`]): the
/// server's without a local player, the client's with its player. Both keep the run's client profile: the client is the
/// profile's player, and the server answers for that player (its Player, policy, ownership, groups, data) by it. Neither
/// keeps the roster (the session's, [`start`]).
pub fn side_options(options: &Options, side: Side) -> Options {
    let mut options = options.clone();
    options.roster = Vec::new();
    match side {
        Side::Server => {
            options.run_context = RunContext::Server;
            options.local_player = false;
        }
        Side::Client => {
            options.run_context = RunContext::Client;
            options.local_player = true;
        }
    }
    options
}

/// A loopback pair: the server's engine made by `new_engine` with the project `spec` mounted, as a server run mounts it (its
/// module chunks interpreted, as `r-engine run` loads them), then the client's engine started (Engine.Start only: its DataModel
/// comes from the server at the join; its engine Luau interpreted too, which is not charged, so no output changes and
/// nothing is compiled to native code; its random seed the run's plus one), linked ([`link`]). `setup` runs on each engine
/// before it starts (a host's bundle source, animations, prefetched modules). With a roster (`options.roster`: the clients after
/// the first) each other client is started so too and linked to the same server ([`link_other`]). Returns the first client's
/// Emulator, which holds the server and the others; [`join`] lets the players in.
pub fn start(new_engine: &dyn Fn(Options) -> Result<Rc<Engine>, String>, options: &Options, spec: &crate::session::mount::ProjectSpec, loopback: Spec, setup: &dyn Fn(&Rc<Engine>, Side)) -> Result<Emulator, String> {
    let server = start_server(new_engine, options, spec, &|engine| setup(engine, Side::Server))?;
    let client = start_client(new_engine, options, None, setup)?;
    link(server, &client.lua, &client.engine, loopback)?;
    start_others(new_engine, options, &client.engine, loopback.latency, setup)?;
    Ok(client)
}

/// A session's other clients (`options.roster`, the clients after the first), each started as [`start`] starts its own (an
/// engine made by `new_engine`, `setup` run on it) and linked to the server `first` holds ([`link_other`]), in roster order:
/// what [`start`] does after [`link`], for a host that makes its first client itself (r-interface's stories). A client that cannot start
/// fails it, named by its place in the roster and its user id. None in a run of one client.
pub fn start_others(new_engine: &dyn Fn(Options) -> Result<Rc<Engine>, String>, options: &Options, first: &Rc<Engine>, latency: u32, setup: &dyn Fn(&Rc<Engine>, Side)) -> Result<(), String> {
    for (index, profile) in options.roster.iter().enumerate() {
        let named = |error: String| format!("roster entry {} (user {}): {error}", index + 2, profile.identity.user_id());
        let other = start_client(new_engine, options, Some((index + 1, profile)), setup).map_err(named)?;
        link_other(first, other, latency).map_err(named)?;
    }
    Ok(())
}

/// A client of [`start`]: the run's own (None), or a roster's other client (its place in the roster and its profile), its
/// random sequence the run's plus one plus its place
fn start_client(new_engine: &dyn Fn(Options) -> Result<Rc<Engine>, String>, options: &Options, other: Option<(usize, &crate::session::client_profile::ClientProfile)>, setup: &dyn Fn(&Rc<Engine>, Side)) -> Result<Emulator, String> {
    let mut client_options = side_options(options, Side::Client);
    if let Some((_, profile)) = other {
        client_options.profile = profile.clone();
    }
    let client_engine = crate::session::timing::time("loopback: client engine", || new_engine(client_options))?;
    crate::session::lua::modules::interpret_modules(&client_engine);
    ready_client(&client_engine);
    if let Some((place, _)) = other {
        client_engine.state.borrow_mut().sched.random_seed += place as f64;
    }
    setup(&client_engine, Side::Client);
    crate::session::timing::time("loopback: client start", || Emulator::start(client_engine, &crate::session::mount::ProjectSpec::default()))
}

/// A loopback pair's server: its engine made by `new_engine` (the server's options of `options`), `setup` run on it, the
/// project `spec` mounted as a server run mounts it (its module chunks interpreted). A host that makes its own client
/// (r-interface's stories) starts this, makes its client from [`side_options`] with [`ready_client`], starts it with no project
/// (its DataModel comes at the join) and [`link`]s the two.
pub fn start_server(new_engine: &dyn Fn(Options) -> Result<Rc<Engine>, String>, options: &Options, spec: &crate::session::mount::ProjectSpec, setup: &dyn Fn(&Rc<Engine>)) -> Result<Emulator, String> {
    own_hash_ids();
    crate::session::lua::modules::warm_engine_luau(&options.repo, true, true);
    let place_roots = spec.place_roots();
    let prescan = crate::session::project::Prescan::start_early(&spec.roots, &place_roots);
    let server_engine = crate::session::timing::time("engine (reflection)", || new_engine(side_options(options, Side::Server)))?;
    crate::session::lua::modules::interpret_modules(&server_engine);
    setup(&server_engine);
    Emulator::start_with_prescan(server_engine, spec, prescan)
}

/// What a loopback client's engine takes before it starts: its own random sequence (the run's seed plus one)
pub fn ready_client(client: &Engine) {
    client.state.borrow_mut().sched.random_seed += 1.0;
}

/// Links a started server and a started client: each gets its endpoint and the remote methods of its side, the client
/// holds the server ([`Engine::peer`]), the server's output goes to the client's list with `side` (one list in program
/// order), and the server's player is made, waiting for the join ([`join`]).
pub fn link(server: Emulator, client_lua: &Lua, client: &Rc<Engine>, spec: Spec) -> Result<(), String> {
    let bridge = Rc::new(Bridge::new(spec.latency));
    // (a pair that steps ahead: a bridge for each side, the server's its own, [`Bridge::split`])
    let server_bridge = if bridge.ahead() {
        let half = Rc::new(Bridge::new(spec.latency));
        half.set_split(true);
        bridge.set_split(true);
        half
    } else {
        bridge.clone()
    };
    for half in halves(&server_bridge, &bridge) {
        half.record_server.set(spec.record_server);
    }
    for engine in [&server.engine, client] {
        engine.state.borrow_mut().ownership.receive_buffer = spec.receive_buffer;
    }
    *server.engine.loopback.borrow_mut() = Some(Rc::new(Endpoint::new(Side::Server, &server_bridge)));
    server.engine.state.borrow_mut().output.side = Some(Side::Server.name());
    remotes::install(&server.lua, &server.engine, Side::Server).map_err(|error| error.to_string())?;
    crate::session::luau_profile::install_server(&server.lua);
    server.engine.state.borrow_mut().output.forward = Some(Rc::downgrade(client));
    crate::session::world::physics::warn_linked_place_solver(&server.engine);
    // (the order the join's copy lists each list in is the order its children came into the containers from now on)
    replicate::install_ranks(&server.engine, &server_bridge);
    // (who the player is, is the client profile's, as the client's own player)
    let profile = server.engine.options.profile.clone();
    connect(&server.lua, &server.engine, client_lua, client, [&server_bridge, &bridge], &profile)?;
    *client.peer.borrow_mut() = Some(Box::new(Link { late_start: RefCell::new(None), late: std::cell::Cell::new(0), others: Vec::new(), other_bridges: Vec::new(), server: Server::Here(server), bridge, server_bridge, record: std::cell::Cell::new(None), in_frame: std::cell::Cell::new(false), frame_lines: Default::default(), waits: std::cell::Cell::new(0), times: Default::default() }));
    Ok(())
}

/// A pair of one client made a link of both sides on one bridge again (a session of several clients never steps ahead): the
/// server's bridge becomes the client's too, before anything ran on the link (between [`link`] and [`link_other`])
fn unsplit(first: &Rc<Engine>) -> Result<(), String> {
    let mut peer = first.peer.borrow_mut();
    let link = peer.as_mut().ok_or("not a loopback client")?;
    if !link.bridge.split() {
        return Ok(());
    }
    let server_bridge = link.server_bridge.clone();
    let client_bridge = std::mem::replace(&mut link.bridge, server_bridge.clone());
    server_bridge.set_split(false);
    *server_bridge.server.borrow_mut() = client_bridge.server.borrow_mut().take();
    let endpoint = first.loopback.borrow_mut().take().ok_or("not a loopback client")?;
    let mut endpoint = Rc::try_unwrap(endpoint).map_err(|_| "the loopback client's endpoint is in use".to_string())?;
    endpoint.bridge = server_bridge.clone();
    endpoint.links = RefCell::new(vec![server_bridge.clone()]);
    *first.loopback.borrow_mut() = Some(Rc::new(endpoint));
    if first.options.physics {
        first.state.borrow_mut().ownership.client = Some(Rc::downgrade(&server_bridge));
    }
    crate::session::services::tools::set_loopback_client(&mut first.state.borrow_mut(), server_bridge);
    Ok(())
}

/// A client's side of a link to the server: its endpoint and remote methods, the server's player for it (made now, a harness's
/// Context.SetJoinData may give it its join data; joined at the join), identified as `profile` says
fn connect(server_lua: &Lua, server: &Rc<Engine>, client_lua: &Lua, client: &Rc<Engine>, [server_bridge, bridge]: [&Rc<Bridge>; 2], profile: &crate::session::client_profile::ClientProfile) -> Result<(), String> {
    *server_bridge.client.borrow_mut() = Rc::downgrade(client);
    *bridge.server.borrow_mut() = Some((server_lua.weak(), Rc::downgrade(server)));
    *client.loopback.borrow_mut() = Some(Rc::new(Endpoint::new(Side::Client, bridge)));
    if client.options.physics { client.state.borrow_mut().ownership.client = Some(Rc::downgrade(bridge)); }
    crate::session::world::ownership::count_seats(client);
    client.state.borrow_mut().output.side = Some(Side::Client.name());
    remotes::install(client_lua, client, Side::Client).map_err(|error| error.to_string())?;
    let client_player = client.world().local_player.ok_or("the client has no local player")?;
    let server_player = {
        let reflection = &server.reflection;
        let name = client.state.borrow().dom.at(client_player).name.clone();
        let mut state = server.state.borrow_mut();
        let class = reflection.class_id("Player").ok_or("no Player class")?;
        let player = core::create_named_str(&mut state, reflection, class, name);
        crate::session::lua::globals::set_identity(&mut state, reflection, player, profile);
        // (the loopback player is no harness's fake one: it does not leave with the run's state)
        state.dom.pin(player);
        player
    };
    for half in halves(server_bridge, bridge) {
        half.player.set(Some((server_player, client_player)));
        half.ids.borrow_mut().pair_both(server_player, client_player);
    }
    // (the client's own player leaves as any player when the server's removal of it arrives: services/players.rs)
    crate::session::services::players::set_loopback_client(&mut client.state.borrow_mut());
    crate::session::services::tools::set_loopback_client(&mut client.state.borrow_mut(), bridge.clone());
    crate::session::services::tools::client_joined(&mut server.state.borrow_mut(), server_player);
    Ok(())
}

/// Links another client of a session (a roster's, [`start`]) to the server `first` (the session's first client) holds: a bridge
/// of its own, its player on the server (whose answers are its own profile's, as a player a harness lets in with one), its
/// output in the run's list (the first client's), each client's lines carrying its player's user id. The first client holds it.
pub fn link_other(first: &Rc<Engine>, other: Emulator, latency: u32) -> Result<(), String> {
    unsplit(first)?;
    let (server_lua, server) = first.peer_server().ok_or("not a loopback client")?;
    let server_end = server.loopback().ok_or("not a loopback server")?;
    let bridge = Rc::new(Bridge::new(latency));
    // (a session of several clients keeps one frame each way: it never steps ahead)
    bridge.not_ahead();
    server_end.bridge.not_ahead();
    let place = server_end.links.borrow().len();
    if place >= 64 {
        return Err("a loopback session has 64 clients at most".into());
    }
    bridge.bit.set(1u64 << place);
    server_end.links.borrow_mut().push(bridge.clone());
    let receive_buffer = server.state.borrow().ownership.receive_buffer;
    other.engine.state.borrow_mut().ownership.receive_buffer = receive_buffer;
    let profile = other.engine.options.profile.clone();
    connect(&server_lua, &server, &other.lua, &other.engine, [&bridge, &bridge], &profile)?;
    crate::session::lua::stubs::add_joined_profile(&server_lua, &server, Rc::new(profile)).map_err(|error| error.to_string())?;
    other.engine.state.borrow_mut().output.forward = Some(Rc::downgrade(first));
    for engine in [first, &other.engine] {
        let user_id = engine.options.profile.identity.user_id();
        engine.state.borrow_mut().output.user_id = Some(user_id as i64);
    }
    server.state.borrow_mut().output.several = true;
    let late = other.engine.options.profile.join_at > 0.0;
    let mut peer = first.peer.borrow_mut();
    let link = peer.as_mut().ok_or("not a loopback client")?;
    if late {
        link.late.set(link.late.get() + 1);
    }
    link.others.push(other);
    link.other_bridges.push(bridge);
    Ok(())
}

/// The session's clients that join at its start, in roster order, `client` the first: (its VM, its engine). One with a later join
/// time joins the session in progress ([`join_late`])
fn session_clients(client_lua: &Lua, client: &Rc<Engine>) -> Vec<(Lua, Rc<Engine>)> {
    let mut clients = vec![(client_lua.weak().try_upgrade().expect("live client"), client.clone())];
    clients.extend(client.other_clients().into_iter().filter(|(_, other)| other.options.profile.join_at <= 0.0));
    clients
}

/// What starts the session's clients that join it in progress ([`join_late`]), set by the host that started the others' harness
/// parts (record/run.rs): `start` runs on each one's VM and engine right after its join's copy. Unset, each starts the place's own
/// client scripts ([`boot`]). Not a loopback client: nothing.
pub fn set_late_start(first: &Engine, start: Option<LateStart>) {
    if let Some(link) = first.peer.borrow().as_ref() {
        *link.late_start.borrow_mut() = start;
    }
}

/// The session's other clients whose join time came by the server's time `now`, as bits of their place in `others` (none until the
/// session joined: a join the server's harness holds holds them too)
fn late_due(link: &Link, now: f64) -> u64 {
    if link.late.get() == 0 || !link.bridge.joined.get() {
        return 0;
    }
    let mut due = 0u64;
    for (index, (other, bridge)) in link.others.iter().zip(&link.other_bridges).enumerate() {
        let at = other.engine.options.profile.join_at;
        // (a time the frames' sum of steps reaches only within rounding counts as reached)
        if at > 0.0 && !bridge.joined.get() && !bridge.left.get() && now + 1e-9 >= at {
            due |= 1u64 << index;
        }
    }
    due
}

/// The server's part of the late joins `due` ([`late_due`]), at the end of its frame, before the frame's changes go out: each
/// client's connection opens (its ServerReplicator), then its Player enters Players (PlayerAdded queued there, its character's
/// load with it: services/players.rs), in roster order, as at the session's join. The frame's flush sends the players to the
/// clients that joined before.
fn admit_late(here: &Emulator, link: &Link, due: u64) -> Result<(), String> {
    let server = &here.engine;
    let mut players = Vec::new();
    for (index, bridge) in link.other_bridges.iter().enumerate() {
        if due & (1u64 << index) != 0 {
            players.push(bridge.player.get().ok_or("no loopback player")?.0);
        }
    }
    let mut opened = false;
    for &player in &players {
        opened |= crate::session::services::starting::open(server, player);
    }
    if opened {
        crate::session::scheduler::flush_deferred(&here.lua, server).map_err(|error| error.to_string())?;
    }
    let service = crate::session::services::get_service(server, server.world().game, "Players").map_err(|_| "no Players")?;
    for player in players {
        crate::session::lua::instance::set_parent(server, player, Some(service)).map_err(|_| "the player cannot join".to_string())?;
    }
    Ok(())
}

/// A client has the join's copy, whichever way it joined (at the session's start, beside a server on a thread of its own, or
/// late): what it makes and starts of its own then
fn arrived(client: &Rc<Engine>) {
    // (a client has an empty ServerScriptService: measured, tools/parity/probes/loopback/replicated_services.luau)
    let _ = crate::session::services::get_service(client, client.world().game, "ServerScriptService");
    crate::session::lua::globals::join_local_player(client);
    regions::begin(client);
}

/// The clients' part of the late joins `due` ([`admit_late`] made the server's), after the server's frame was sent: each gets the
/// join's copy of the server's replicated containers as they are now ([`replicate::join_late`]), its local player StarterPlayer's
/// settings from it, and steps from this frame on; then its harness part or the place's own client scripts start
/// ([`set_late_start`]), as those of the clients that joined at the start did.
fn join_late(here: &Emulator, link: &Link, due: u64) -> Result<(), String> {
    let frames = here.engine.state.borrow().sched.frame;
    for (index, (other, bridge)) in link.others.iter().zip(&link.other_bridges).enumerate() {
        if due & (1u64 << index) == 0 {
            continue;
        }
        let profile = &other.engine.options.profile;
        let named = |error: String| format!("roster entry {} (user {}) joining at {}s: {error}", index + 2, profile.identity.user_id(), profile.join_at);
        let (server_player, client_player) = bridge.player.get().ok_or("no loopback player")?;
        let joiner = replicate::Joining { client: &other.engine, bridge, server_bridge: bridge, server_player, client_player };
        // (the join's copy is the client's boot: its scripts start below)
        let quiet = crate::session::scripts::Quiet::enter(&mut other.engine.state.borrow_mut());
        let joined = replicate::join_late(&here.engine, &joiner);
        quiet.leave(&mut other.engine.state.borrow_mut());
        joined.map_err(named)?;
        arrived(&other.engine);
        bridge.joined.set(true);
        bridge.joined_at.set(frames);
        link.late.set(link.late.get().saturating_sub(1));
        let start = link.late_start.borrow();
        match start.as_ref() {
            Some(start) => start(&other.lua, &other.engine).map_err(named)?,
            None => {
                boot(&other.lua, &other.engine, Side::Client).map_err(named)?;
                crate::session::scheduler::flush_deferred(&other.lua, &other.engine).map_err(|error| named(error.to_string()))?;
            }
        }
    }
    link.server_bridge.ranks.borrow_mut().after_join(link.late.get() != 0);
    Ok(())
}

/// How many frames a session's server runs alone before its players join ([`lead`]). A play test's server always ran some, however
/// its scripts start (one that yields, one that works for 1.5 s first) and however large the place (20,000 parts), but their number
/// is the session's loading time, not a constant: 4 to 19 Heartbeats, 6 in the middle of 20 sessions, on a 60 fps server with no
/// network delay (Studio 0.751 run by our own automation tool), 68 to 134 in 12 play tests of an unmodified Studio 0.751 with a
/// 240 fps server and 100 ms of delay each way. So it is the middle one at r-engine's own frame rate.
pub const JOIN_LEAD_FRAMES: u32 = 6;

/// The server's frames alone before the join, `frame` seconds each: its scripts ran to their first yield, and go on through
/// [`JOIN_LEAD_FRAMES`] frames. None when its harness held the join or asked for it by then (Context.HoldJoin, Context.Join): the
/// join is its own to time, and gets none of these frames. Else where the server's clocks are now, for the clients
/// ([`start_clocks`]); a HoldJoin after the first yield comes too late, and does nothing. `stop` ends the frames (a run that is over).
pub fn lead(lua: &Lua, server: &Rc<Engine>, bridge: &Bridge, frame: f64, stop: &dyn Fn() -> bool) -> Result<Option<crate::session::scheduler::ClockStart>, String> {
    if bridge.hold_join.get() || bridge.join_asked.get() {
        return Ok(None);
    }
    server.state.borrow_mut().sched.run_alone();
    crate::session::scheduler::flush_deferred(lua, server).map_err(|error| error.to_string())?;
    for _ in 0..JOIN_LEAD_FRAMES {
        if stop() {
            break;
        }
        crate::session::scheduler::step_one(lua, server, Some(frame)).map_err(|error| error.to_string())?;
        replicate::flush(server, bridge);
    }
    bridge.hold_join.set(false);
    let sched = &mut server.state.borrow_mut().sched;
    sched.run_begins();
    Ok(Some(sched.clock_start()))
}

/// The clients that join after the server's frames alone ([`lead`]) start their clocks beside its own, before the join's copy. One
/// that joins the session later (a roster entry's `joinAt`) starts its own at its join, and so does a held join's.
pub fn start_clocks(client_lua: &Lua, client: &Rc<Engine>, start: Option<crate::session::scheduler::ClockStart>) {
    let Some(start) = start else { return };
    for (_, engine) in session_clients(client_lua, client) {
        let sched = &mut engine.state.borrow_mut().sched;
        sched.start_beside(start);
        crate::startup::services::in_motion::start_step_bindings(&engine, sched.time());
    }
}

/// The players join (before the clients' harnesses start, after the server's frames alone, [`lead`], unless its harness held it): each client's
/// connection opens (a ServerReplicator in a NetworkServer a script looked into, whose ChildAdded runs at the server's
/// resumption then, before the players come in), then each server
/// Player enters Players in roster order (its containers made and PlayerAdded fired there, as for any joining player of a
/// server), then each client gets a copy of the server's replicated containers (replicate.rs), its local player takes
/// StarterPlayer's settings from that copy, and the server's changes replicate from now on. A session's clients join
/// together, at one frame boundary (a real session's join one after another).
pub fn join(client_lua: &Lua, client: &Rc<Engine>) -> Result<(), String> {
    if client.server_threaded() {
        let peer = client.peer.borrow();
        let link = peer.as_ref().ok_or("not a loopback client")?;
        if link.bridge.joined.get() {
            return Ok(());
        }
        return join_threaded(client, link);
    }
    let Some((server_lua, server)) = client.peer_server() else { return Err("not a loopback client".into()) };
    let endpoint = client.loopback().ok_or("not a loopback client")?;
    if endpoint.bridge.joined.get() {
        return Ok(());
    }
    let clients = session_clients(client_lua, client);
    let bridges: Vec<Rc<Bridge>> = clients.iter().map(|(_, engine)| engine.loopback().map(|endpoint| endpoint.bridge.clone()).ok_or("not a loopback client")).collect::<Result<_, _>>()?;
    // (each client's server side: its own bridge, or the server's of a split pair)
    let server_end = server.loopback().ok_or("not a loopback server")?;
    let server_bridges: Vec<Rc<Bridge>> = bridges.iter().map(|bridge| if bridge.split() { server_end.bridge.clone() } else { bridge.clone() }).collect();
    // (each client's connection opens first: a ServerReplicator a resumption before its player, services/starting.rs open)
    let mut opened = false;
    for bridge in &bridges {
        let (server_player, _) = bridge.player.get().ok_or("no loopback player")?;
        opened |= crate::session::services::starting::open(&server, server_player);
    }
    if opened {
        crate::session::scheduler::flush_deferred(&server_lua, &server).map_err(|error| error.to_string())?;
    }
    let players = crate::session::services::get_service(&server, server.world().game, "Players").map_err(|_| "no Players")?;
    let mut joining = Vec::with_capacity(clients.len());
    for (((_, engine), bridge), server_bridge) in clients.iter().zip(&bridges).zip(&server_bridges) {
        let (server_player, client_player) = bridge.player.get().ok_or("no loopback player")?;
        crate::session::lua::instance::set_parent(&server, server_player, Some(players)).map_err(|_| "the player cannot join".to_string())?;
        joining.push(replicate::Joining { client: engine, bridge, server_bridge, server_player, client_player });
    }
    // (the containers a server makes for a joining player pair with the client's: by class, made where it has none)
    // (the join's copy is the client's boot: its scripts are the harness's to start, scripts.rs)
    let quiets: Vec<crate::session::scripts::Quiet> = clients.iter().map(|(_, engine)| crate::session::scripts::Quiet::enter(&mut engine.state.borrow_mut())).collect();
    // (a split pair's join: each side's part apart, replicate.rs join_split)
    let joined = match joining.as_slice() {
        [joiner] if joiner.bridge.split() && !replicate::join_by_copy() => replicate::join_split(&server, joiner),
        _ => replicate::join(&server, &joining),
    };
    for (quiet, (_, engine)) in quiets.into_iter().zip(&clients) {
        quiet.leave(&mut engine.state.borrow_mut());
    }
    joined?;
    // (a pair that steps ahead: the join's pairs are both sides' from its first frame)
    if let [bridge] = bridges.as_slice()
        && bridge.split()
        && let Some(client_end) = client.loopback()
    {
        trade(&server_end.bridge, bridge);
        lazy::exchange(&server_end, &client_end);
        bridge.server_default_sounds.set(server.default_sounds.get());
    }
    let frames = server.state.borrow().sched.frame;
    for (((_, engine), bridge), server_bridge) in clients.iter().zip(&bridges).zip(&server_bridges) {
        arrived(engine);
        for half in halves(server_bridge, bridge) {
            half.joined.set(true);
            half.joined_at.set(frames);
        }
    }
    Ok(())
}

/// The engine a loopback recording samples: the first client's, the server's (`--record-side server`), or another client's
/// (`--record-side client:<userId>`, [`Link::record`]); any other engine itself
pub fn recorded(engine: &Rc<Engine>) -> Rc<Engine> {
    let peer = engine.peer.borrow();
    let Some(link) = peer.as_ref() else { return engine.clone() };
    if link.bridge.record_server.get()
        && let Some(here) = link.server.here()
    {
        return here.engine.clone();
    }
    match link.record.get() {
        Some(user) => link.others.iter().find(|other| other.engine.options.profile.identity.user_id() == user).map_or_else(|| engine.clone(), |other| other.engine.clone()),
        None => engine.clone(),
    }
}

/// A loopback run with no harness starts each side from the place's own scripts, as a 0.747 play session starts a place's
/// (Roblox, a Rojo-built place holding a LocalScript and a Legacy, Client and Server Script in each container; two captures,
/// the same: docs/engine.md "Script starts and stops"). The server runs every enabled Script whose RunContext is Legacy under
/// Workspace or ServerScriptService, and every one whose RunContext is Server anywhere (ServerStorage, ReplicatedStorage,
/// ReplicatedFirst, Lighting and the Starter containers too). The client copies StarterPlayerScripts' children into its
/// PlayerScripts, then runs every enabled LocalScript under ReplicatedFirst, its PlayerScripts, PlayerGui and Backpack, and
/// every enabled Script whose RunContext is Client anywhere, the Starter containers too (so StarterPlayerScripts' Client
/// Script runs there and as its PlayerScripts copy): ReplicatedFirst's first, in their tree order, before the game is loaded
/// (IsLoaded false), in a place that has not arrived yet (replicate.rs `stage`: the Workspace holds its Camera, the other
/// containers nothing, the services their starting values, the player its PlayerGui and PlayerScripts); then the game loads:
/// the rest of the place arrives, its events fired (replicate.rs `load`), StarterPlayerScripts' children are copied into
/// PlayerScripts, the rest's starts are queued in [`load_order`] and the DataModel's Loaded fires after them (services/starting.rs
/// "Loaded"); then the player's StarterGear and Backpack arrive. The server starts its scripts in the tree's order, one a session
/// gives (a session's order differs between sessions of one file: E12 in docs/engine.md). Each starts once.
pub fn boot(lua: &Lua, engine: &Rc<Engine>, side: Side) -> Result<(), String> {
    crate::session::scheduler::read_signal_mode(engine);
    if side == Side::Server {
        let (scripts, _) = eligible(engine, side);
        for script in scripts {
            crate::session::scripts::start_now(lua, engine, script).map_err(|error| error.to_string())?;
        }
        // (from here on scripts that come to run start, and those that leave stop: scripts.rs)
        crate::session::scripts::open(&mut engine.state.borrow_mut());
        return Ok(());
    }
    let staged = replicate::stage(engine);
    // (the server's, which came with the stage)
    crate::session::scheduler::read_signal_mode(engine);
    if staged.is_none() {
        copy_player_scripts(engine);
    }
    let (scripts, first) = eligible(engine, side);
    crate::session::services::starting::begin_load(&mut engine.state.borrow_mut());
    let started = scripts[..first].iter().try_for_each(|&script| crate::session::scripts::start_now(lua, engine, script));
    // (the load, before scripts that come to run start: the boot queues them)
    let rest = match &staged {
        Some(load) => {
            replicate::load(engine, load);
            crate::session::scheduler::read_signal_mode(engine);
            copy_player_scripts(engine);
            let (scripts, first) = eligible(engine, side);
            load_order(engine, &scripts[first..])
        }
        None => load_order(engine, &scripts[first..]),
    };
    crate::session::scripts::open(&mut engine.state.borrow_mut());
    {
        let mut state = engine.state.borrow_mut();
        for script in rest {
            crate::session::scripts::queue_start(&mut state, script);
        }
    }
    crate::session::services::starting::finish_load(engine);
    if let Some(load) = &staged {
        replicate::load_after(engine, load);
    }
    started.map_err(|error| error.to_string())
}

/// StarterPlayer.StarterPlayerScripts' children, copied into the local player's PlayerScripts as a joining client does
#[doc(hidden)]
pub fn copy_player_scripts(engine: &Rc<Engine>) {
    let Some(player) = engine.world().local_player else { return };
    let game = engine.world().game;
    let Some(starter) = crate::session::services::find_service(engine, game, "StarterPlayer") else { return };
    let templates = crate::session::lua::instance::find_first_child(engine, starter, Some(b"StarterPlayerScripts"), false);
    let scripts = engine.reflection.class_id("PlayerScripts").and_then(|class| engine.state.borrow().dom.find_child_of_class(player, class));
    let (Some(templates), Some(scripts)) = (templates, scripts) else { return };
    crate::session::project::materialize_deep(engine, templates);
    let children = engine.state.borrow().dom.at(templates).children.to_vec();
    for child in children {
        if let Some(copy) = crate::session::lua::instance::clone(engine, child) {
            let _ = crate::session::lua::instance::set_parent(engine, copy, Some(scripts));
        }
    }
}

/// The scripts `side` starts, in GetDescendants' order but a client's ReplicatedFirst's first, and how many of them are those
fn eligible(engine: &Rc<Engine>, side: Side) -> (Vec<InstanceId>, usize) {
    let reflection = &engine.reflection;
    let world = engine.world();
    let class = |name: &str| reflection.class_id(name);
    let (Some(script), Some(local)) = (class("Script"), class("LocalScript")) else { return (Vec::new(), 0) };
    let run_context = reflection.name_id("RunContext");
    let item = |name: &str| reflection.enum_item("RunContext", name);
    let (legacy, server_context, client_context) = (item("Legacy"), item("Server"), item("Client"));
    let enabled = reflection.name_id("Enabled");
    let disabled = reflection.name_id("Disabled");
    let service = |name: &str| crate::session::services::find_service(engine, world.game, name);
    let (server_scripts, first) = (service("ServerScriptService"), service("ReplicatedFirst"));
    let containers: Vec<InstanceId> = match world.local_player {
        Some(player) => engine.state.borrow().dom.at(player).children.to_vec(),
        None => Vec::new(),
    };
    let state = engine.state.borrow();
    let under = |id: InstanceId, ancestor: Option<InstanceId>| ancestor.is_some_and(|ancestor| state.dom.is_descendant_of(id, ancestor));
    // (a client's ReplicatedFirst scripts, which start first)
    let mut early = Vec::new();
    let mut out = Vec::new();
    for id in state.dom.descendants(world.game) {
        let instance = state.dom.at(id);
        if instance.class != script && instance.class != local {
            continue;
        }
        let on = enabled.and_then(|name| state.dom.boolean(id, name)).unwrap_or(true) && !disabled.and_then(|name| state.dom.boolean(id, name)).unwrap_or(false);
        if !on {
            continue;
        }
        let context = run_context.and_then(|name| state.dom.raw_get(id, name)).and_then(crate::session::Value::as_enum);
        let runs = match side {
            Side::Server => {
                instance.class == script
                    && (((context.is_none() || context == legacy) && (under(id, Some(world.workspace)) || under(id, server_scripts)))
                        || (context.is_some() && context == server_context))
            }
            Side::Client => {
                if instance.class == local {
                    under(id, first) || containers.iter().any(|&container| state.dom.is_descendant_of(id, container))
                } else {
                    context.is_some() && context == client_context
                }
            }
        };
        if runs {
            if side == Side::Client && under(id, first) { early.push(id) } else { out.push(id) }
        }
    }
    let first = early.len();
    early.extend(out);
    (early, first)
}

/// The services whose scripts a 0.747 client starts at its load in this order (the services a measurement held; any other
/// follows them in the DataModel's order)
const LOAD_ORDER: &[&str] = &[
    "TextChatService", "ReplicatedStorage", "LocalizationService", "Chat", "Teams", "Workspace", "StarterPlayer", "StarterGui",
    "StarterPack", "SoundService", "MaterialService", "Lighting",
];

/// `starts` (scripts a client starts at its load) in the order a 0.747 client starts them (measured: Roblox, places `rojo
/// build` made with Client Scripts and LocalScripts in and under 12 services, folders two and three deep, two folders and two
/// ScreenGuis in one parent, a Script holding a Script and one holding a Folder; the same order in two sessions of each and
/// whatever the file's order or SignalBehavior: E12 in docs/engine.md). First what the services' containers hold, service by
/// service in [`LOAD_ORDER`]: in a container, what its containers hold (and the containers its scripts hold), its last child
/// first, then its own scripts, its last first, each after the scripts it holds; StarterPlayerScripts', then its PlayerScripts
/// copies in their order. Then the services' own scripts, service by service, the last first. A script the walk does not reach (a
/// LocalScript a boot finds in the player's PlayerGui or Backpack) comes last, in the tree's order.
fn load_order(engine: &Rc<Engine>, starts: &[InstanceId]) -> Vec<InstanceId> {
    if starts.len() < 2 {
        return starts.to_vec();
    }
    let reflection = &engine.reflection;
    let world = engine.world();
    let service = |name: &str| crate::session::services::find_service(engine, world.game, name);
    let mut services: Vec<InstanceId> = LOAD_ORDER.iter().filter_map(|name| service(name)).collect();
    let skipped = [service("ReplicatedFirst"), service("Players")];
    let starter = service("StarterPlayer");
    let state = engine.state.borrow();
    for &child in state.dom.at(world.game).children.iter() {
        if !services.contains(&child) && !skipped.contains(&Some(child)) {
            services.push(child);
        }
    }
    let (script, local) = (reflection.class_id("Script"), reflection.class_id("LocalScript"));
    let is_script = |id: InstanceId| {
        let class = Some(state.dom.at(id).class);
        class == script || class == local
    };
    let child_of = |parent: Option<InstanceId>, class: &str| parent.zip(reflection.class_id(class)).and_then(|(parent, class)| state.dom.find_child_of_class(parent, class));
    let player_starts = child_of(starter, "StarterPlayerScripts");
    let copies = child_of(world.local_player, "PlayerScripts");
    let wanted: rustc_hash::FxHashSet<InstanceId> = starts.iter().copied().collect();
    let mut done = rustc_hash::FxHashSet::default();
    let mut order = Vec::with_capacity(starts.len());
    enum Step {
        /// A container: what its containers hold, then its own scripts
        Visit(InstanceId),
        /// What `id`'s containers, and those of its scripts, hold: its last child first
        Containers(InstanceId),
        /// `id`'s own scripts, its last first
        Own(InstanceId),
        /// A script, after the scripts it holds
        Script(InstanceId),
        Start(InstanceId),
        /// The PlayerScripts copies of StarterPlayerScripts' children
        Copies,
    }
    // (a stack: what runs first is pushed last)
    let mut stack: Vec<Step> = services.iter().rev().map(|&service| Step::Own(service)).collect();
    stack.extend(services.iter().rev().map(|&service| Step::Containers(service)));
    while let Some(step) = stack.pop() {
        match step {
            Step::Visit(id) => {
                if Some(id) == player_starts {
                    stack.push(Step::Copies);
                }
                stack.push(Step::Own(id));
                stack.push(Step::Containers(id));
            }
            Step::Containers(id) => {
                for &child in state.dom.at(id).children.iter() {
                    if !is_script(child) {
                        stack.push(Step::Visit(child));
                        continue;
                    }
                    for &held in state.dom.at(child).children.iter() {
                        if !is_script(held) {
                            stack.push(Step::Visit(held));
                        }
                    }
                }
            }
            Step::Own(id) => stack.extend(state.dom.at(id).children.iter().filter(|&&child| is_script(child)).map(|&child| Step::Script(child))),
            Step::Script(id) => {
                stack.push(Step::Start(id));
                stack.extend(state.dom.at(id).children.iter().filter(|&&child| is_script(child)).map(|&child| Step::Script(child)));
            }
            Step::Start(id) => {
                if wanted.contains(&id) && done.insert(id) {
                    order.push(id);
                }
            }
            Step::Copies => {
                for id in copies.map(|copies| state.dom.descendants(copies)).unwrap_or_default() {
                    if wanted.contains(&id) && done.insert(id) {
                        order.push(id);
                    }
                }
            }
        }
    }
    order.extend(starts.iter().filter(|&&id| done.insert(id)));
    order
}

/// A client's player leaves (Context.Leave), at a frame boundary: it leaves the server's Players (PlayerRemoving there), the
/// client steps no more, and the server's calls waiting on that client raise. A session's other clients go on.
pub fn leave(client_engine: &Rc<Engine>) -> Result<(), String> {
    if client_engine.server_threaded() {
        return leave_threaded(client_engine);
    }
    let Some((server_lua, server)) = client_engine.peer_server() else { return Ok(()) };
    let Some(endpoint) = client_engine.loopback() else { return Ok(()) };
    let bridge = &endpoint.bridge;
    if bridge.left.get() || !bridge.joined.get() {
        return Ok(());
    }
    let server_end = server.loopback();
    let server_bridge = match &server_end {
        Some(server_end) if bridge.split() => server_end.bridge.clone(),
        _ => bridge.clone(),
    };
    for half in halves(&server_bridge, bridge) {
        half.left.set(true);
    }
    // (a client its server cut off: its player is gone there already)
    if server_bridge.let_go.get() {
        return Ok(());
    }
    if let Some((server_player, _)) = bridge.player.get() {
        // (the engine's own step, its character's removal with it: services/players.rs; no script pays for it)
        let muted = crate::session::scheduler::Muted::raise(&server.state.borrow().sched.muted);
        let _ = crate::session::lua::instance::set_parent(&server, server_player, None);
        drop(muted);
    }
    if let Some(server_end) = server_end {
        remotes::player_left(&server_lua, &server, &server_end, &server_bridge).map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// [`leave`] of a client whose server is on a thread of its own: its side left, then the server's part in a call, which takes that
/// first (the server's side left too)
fn leave_threaded(client: &Rc<Engine>) -> Result<(), String> {
    let Some(endpoint) = client.loopback() else { return Ok(()) };
    let bridge = &endpoint.bridge;
    if bridge.left.get() || !bridge.joined.get() {
        return Ok(());
    }
    bridge.left.set(true);
    let peer = client.peer.borrow();
    let link = peer.as_ref().ok_or("not a loopback client")?;
    link.on_server(client, |lua, server| -> Result<(), String> {
        let Some(server_end) = server.loopback() else { return Ok(()) };
        let server_bridge = server_end.bridge.clone();
        if server_bridge.let_go.get() {
            return Ok(());
        }
        if let Some((server_player, _)) = server_bridge.player.get() {
            let muted = crate::session::scheduler::Muted::raise(&server.state.borrow().sched.muted);
            let _ = crate::session::lua::instance::set_parent(server, server_player, None);
            drop(muted);
        }
        remotes::player_left(lua, server, &server_end, &server_bridge).map_err(|error| error.to_string())
    })
}

/// Whether a client of `link` (the first, then the others) wants to leave at this boundary (Context.Leave)
fn leave_asked(bridge: &Bridge) -> bool {
    bridge.leave_asked.get() && !bridge.left.get()
}

/// Whether a client of a session steps this frame: it joined and has not left
fn stepping(bridge: &Bridge) -> bool {
    bridge.joined.get() && !bridge.left.get()
}

/// One frame of the pair ([`crate::session::scheduler::step`] of a linked client): the server's frame, then the client's (once the
/// player joined and while it has not left), each followed by sealing what it sent; in a run in Studio, a pair of one client steps
/// the client's frame first ([`step_both`]). What the client sent between frames (its harness's start) goes out first. A session
/// of several clients steps the server, then each client in roster order.
pub fn step_pair(lua: &Lua, client: &Rc<Engine>, duration: Option<f64>) -> LuaResult<()> {
    step_both(lua, client, Some(duration), duration)
}

/// A frame of the pair in which the client steps `duration` and its server `server`, or stands when that is None. A live
/// Roblox server steps 60 times a second whatever its client draws at, so a window drawing faster steps its server only once
/// a 60th of a second has gathered (r-interface play's fixed server). What the server sent reaches the client in its next frame as in
/// any frame; what the client sends waits for the server's next one. A session of several clients steps its server in every
/// frame, by `duration`, as [`step_pair`] does.
pub fn step_sides(lua: &Lua, client: &Rc<Engine>, server: Option<f64>, duration: f64) -> LuaResult<()> {
    step_both(lua, client, server.map(Some), Some(duration))
}

/// [`step_pair`] with the server's own frame: `server` None leaves it standing (one client only)
fn step_both(lua: &Lua, client: &Rc<Engine>, server: Option<Option<f64>>, duration: Option<f64>) -> LuaResult<()> {
    // (the link borrowed once in the common case: no leave asked costs one RefCell borrow and zero Rc clones)
    let mut peer = client.peer.borrow();
    let Some(link) = peer.as_ref() else {
        drop(peer);
        return crate::session::scheduler::step_one(lua, client, duration);
    };
    let first_leaving = leave_asked(&link.bridge);
    let other_leaving = !link.other_bridges.is_empty() && link.other_bridges.iter().any(|bridge| leave_asked(bridge));
    if first_leaving || other_leaving {
        drop(peer);
        if first_leaving {
            leave(client).map_err(LuaError::message)?;
        }
        if other_leaving {
            for (_, other) in client.other_clients() {
                if other.loopback().is_some_and(|endpoint| leave_asked(&endpoint.bridge)) {
                    leave(&other).map_err(LuaError::message)?;
                }
            }
        }
        peer = client.peer.borrow();
    }
    let Some(link) = peer.as_ref() else {
        drop(peer);
        return crate::session::scheduler::step_one(lua, client, duration);
    };
    let bridge = &link.bridge;
    let here = match &link.server {
        Server::Here(here) => here,
        Server::Thread(thread) => return step_threaded(lua, client, link, thread, server, duration),
    };
    if link.others.is_empty() && bridge.ahead() {
        return step_ahead(lua, client, link, here, server, duration);
    }
    if link.others.is_empty() {
        bridge.seal(Side::Client);
        // (a run in Studio: the client's frame, then its server's. A Studio play test's client reads its time() at a remote's
        // arrival as of its own last Heartbeat (recording parity-loopback/remote_time), and that is not below the time() its server
        // sent from the Heartbeat of the frame before (recording parity-loopback/server_time, three sessions): the client's last
        // Heartbeat came after its server's. Each side still hears the other's frame at its next receive point, so an echo
        // comes back within a frame either way (parity-loopback/remote_latency). A run outside Studio keeps the server first.)
        let client_first = client.options.studio;
        if client_first && stepping(bridge) {
            if let Some(server) = server {
                crate::session::scheduler::share_frame(&here.engine, client, [server, duration]);
            }
            crate::session::scheduler::step_one(lua, client, duration)?;
            bridge.seal(Side::Client);
        }
        if let Some(server) = server {
            // (a frame of the pair lasts as long as the longer side's work)
            if !client_first && stepping(bridge) {
                crate::session::scheduler::share_frame(&here.engine, client, [server, duration]);
            }
            link.step_here(here, server)?;
            if !replicate::flush_and_seal(&here.engine, bridge) {
                bridge.seal(Side::Server);
            }
            // (the server took the player out in this frame: the client gets the frame, its own leave in it, then nothing more)
            if stepping(bridge) && !bridge.let_go.get() && player_gone(&here.engine, bridge) {
                cut(&here.lua, &here.engine, bridge)?;
            }
        }
        if !client_first && stepping(bridge) {
            crate::session::scheduler::step_one(lua, client, duration)?;
            bridge.seal(Side::Client);
        }
        return Ok(());
    }
    // a session of several clients: what each client sent between frames goes out, the frame lasts as long as the longest side's
    // work, the server steps and its frame's messages go to each client, then each client steps in roster order
    bridge.seal(Side::Client);
    for other_bridge in &link.other_bridges {
        other_bridge.seal(Side::Client);
    }
    crate::session::scheduler::share_frames(
        &|visit: &mut crate::session::scheduler::EngineVisit<'_>| {
            visit(&here.engine);
            if stepping(bridge) {
                visit(client);
            }
            for (other, other_bridge) in link.others.iter().zip(&link.other_bridges) {
                if stepping(other_bridge) {
                    visit(&other.engine);
                }
            }
        },
        duration,
    );
    link.step_here(here, duration)?;
    if link.late.get() != 0 {
        link.server_bridge.ranks.borrow_mut().finish_admission();
    }
    // (the roster's clients whose join time this frame reached: their players come in before the frame's changes go out)
    let late = late_due(link, here.engine.state.borrow().sched.now);
    if late != 0 {
        admit_late(here, link, late).map_err(LuaError::message)?;
    }
    if !replicate::flush_and_seal(&here.engine, bridge) {
        bridge.seal(Side::Server);
        for other_bridge in &link.other_bridges {
            other_bridge.seal(Side::Server);
        }
    }
    let gone_mask = {
        let server_state = here.engine.state.borrow();
        let mut mask = 0u64;
        if stepping(bridge) && !bridge.let_go.get() && player_gone_in(&server_state, bridge) {
            mask |= 1;
        }
        for (index, other_bridge) in link.other_bridges.iter().enumerate() {
            if stepping(other_bridge) && !other_bridge.let_go.get() && player_gone_in(&server_state, other_bridge) {
                mask |= 1u64 << (index + 1);
            }
        }
        mask
    };
    if gone_mask != 0 {
        if gone_mask & 1 != 0 {
            cut(&here.lua, &here.engine, bridge)?;
        }
        for (index, other_bridge) in link.other_bridges.iter().enumerate() {
            if gone_mask & (1u64 << (index + 1)) != 0 {
                cut(&here.lua, &here.engine, other_bridge)?;
            }
        }
    }
    if late != 0 {
        join_late(here, link, late).map_err(LuaError::message)?;
    }
    if stepping(bridge) {
        crate::session::scheduler::step_one(lua, client, duration)?;
        bridge.seal(Side::Client);
    }
    for (other, other_bridge) in link.others.iter().zip(&link.other_bridges) {
        if stepping(other_bridge) {
            crate::session::scheduler::step_one(&other.lua, &other.engine, duration)?;
            other_bridge.seal(Side::Client);
        }
    }
    Ok(())
}

/// A frame of a pair that steps ahead ([`Bridge::ahead`]), each side on a bridge of its own ([`Bridge::split`]): at the boundary
/// what the client sent between frames goes out, then the server steps and the client steps, neither taking what the other sends in
/// this frame nor seeing what it changes in its bridge; then the server's changes and messages are sealed and the client is cut
/// off if the server took its player out in this frame, and at the frame's end boundary what the server's side sealed and set
/// reaches the client's (a cut-off first, so what the client sent in this frame goes nowhere), the client's messages are sealed, and
/// what the client's side sealed and set reaches the server's: each side's messages due at the other's next frame. The server's step
/// comes first, so whatever the client reads of the server during its step (lazy.rs, bundles) is the server after its frame, as
/// when the two step at once and the client waits for the server's frame to end.
/// Studio Server Authority steps the client first on both split paths (see split::client_first).
fn step_ahead(lua: &Lua, client: &Rc<Engine>, link: &Link, here: &Emulator, server: Option<Option<f64>>, duration: Option<f64>) -> LuaResult<()> {
    let server_bridge = &link.server_bridge;
    // (what either side changed of the pairs between frames: a host's, a harness's; what the client sent between frames)
    boundary(link, &here.engine, client, true);
    let client_steps = stepping(&link.bridge);
    let client_first = client_steps && server.is_some() && split::client_first(client);
    if let Some(server) = server {
        // (a frame of the pair lasts as long as the longer side's work)
        // (each side's share of it, the server's first: what share_frame makes, with the two sides apart)
        if client_steps
            && let Some(server_lead) = crate::session::scheduler::frame_lead(&here.engine, server)
            && let Some(client_lead) = crate::session::scheduler::frame_lead(client, duration)
        {
            let lead = server_lead.max(client_lead);
            crate::session::scheduler::take_lead(&here.engine, server, lead);
            crate::session::scheduler::take_lead(client, duration, lead);
        }
        if client_first {
            crate::session::scheduler::step_one(lua, client, duration)?;
        }
        split::request(client, &link.bridge).deliver(&here.engine);
        link.step_here(here, server)?;
    }
    if client_steps && !client_first {
        crate::session::scheduler::step_one(lua, client, duration)?;
    }
    if server.is_some() {
        if !replicate::flush_and_seal(&here.engine, server_bridge) {
            server_bridge.seal(Side::Server);
        }
        // (the server took the player out in this frame: what the client sent in it goes nowhere, and it hears the frame, its own
        // leave in it, then nothing more)
        if client_steps && !server_bridge.let_go.get() && player_gone(&here.engine, server_bridge) {
            cut(&here.lua, &here.engine, server_bridge)?;
        }
    }
    boundary(link, &here.engine, client, client_steps);
    if server.is_some() {
        split::reply(&here.engine).deliver(client, &link.bridge);
    }
    Ok(())
}

/// A boundary of a pair that steps ahead: what the server's side sealed, paired and set reaches the client's; the client's messages
/// are sealed (`seal`); what the client's side sealed, paired and set reaches the server's (a client that closed its connection in
/// the frame: the server takes its Kick now); each side learns what the other made of the snapshot
fn boundary(link: &Link, server: &Engine, client: &Engine, seal: bool) {
    let (server_bridge, bridge) = (&link.server_bridge, &link.bridge);
    bridge.arrive(server_bridge.depart(Side::Server));
    if seal {
        bridge.seal(Side::Client);
    }
    if server_bridge.arrive(bridge.depart(Side::Client)) {
        closed_by_client(server, server_bridge);
    }
    if let (Some(server_end), Some(client_end)) = (server.loopback(), client.loopback()) {
        lazy::exchange(&server_end, &client_end);
    }
}

/// [`boundary`] with no seal, both ways (the join)
fn trade(server_bridge: &Bridge, bridge: &Bridge) -> bool {
    bridge.arrive(server_bridge.depart(Side::Server));
    server_bridge.arrive(bridge.depart(Side::Client))
}

/// The bridges of a link's two sides: one, or two when it is split
fn halves<'a>(server_bridge: &'a Rc<Bridge>, bridge: &'a Rc<Bridge>) -> impl Iterator<Item = &'a Rc<Bridge>> {
    std::iter::once(bridge).chain((!Rc::ptr_eq(server_bridge, bridge)).then_some(server_bridge))
}

/// A frame of a pair that steps ahead whose server is on a thread of its own: [`step_ahead`]'s frame with the two sides at once. At the
/// frame's start the server takes what the client handed over and its share of the frame's lead comes back; then its step goes to its
/// thread and the client steps here, its lines kept back; then the server's side of the frame's end reaches the client (a cut-off
/// first), the server's lines go into the list before the client's, and the client seals. What the client sealed reaches the server
/// with the next call.
fn step_threaded(lua: &Lua, client: &Rc<Engine>, link: &Link, thread: &thread::EngineThread, server: Option<Option<f64>>, duration: Option<f64>) -> LuaResult<()> {
    let bridge = &link.bridge;
    bridge.seal(Side::Client);
    let client_steps = stepping(bridge);
    let from = link.hand_over(client);
    let begin = server.filter(|_| client_steps);
    let (server_lead, back) = link.waiting(|| {
        thread.call(move |_, engine| {
            server_takes(engine, from);
            let lead = begin.and_then(|duration| crate::session::scheduler::frame_lead(engine, duration));
            (lead, server_gives(engine))
        })
    });
    let mut lines = link.take_from_server(client, back);
    // (a frame of the pair lasts as long as the longer side's work: each side's share, the server's first)
    let lead = server_lead.and_then(|server_lead| crate::session::scheduler::frame_lead(client, duration).map(|client_lead| server_lead.max(client_lead)));
    // (the client's frame is profiled: the server's step is too, on its thread)
    let profiled = crate::session::profile::active();
    let phase = crate::session::luau_profile::phase_here();
    if let Some(lead) = lead {
        crate::session::scheduler::take_lead(client, duration, lead);
    }
    client.state.borrow_mut().output.hold();
    let step_client = || {
        link.in_frame.set(true);
        let stepped = if client_steps { crate::session::scheduler::step_one(lua, client, duration) } else { Ok(()) };
        link.in_frame.set(false);
        stepped
    };
    let early = split::client_first(client).then(step_client);
    let pending = server.map(|server_duration| {
        let request = split::request(client, bridge);
        thread.post(move |lua, engine| -> Result<(FromServer, split::Reply, f64, Option<crate::session::profile::Report>), String> {
            request.deliver(engine);
            if let Some(lead) = lead {
                crate::session::scheduler::take_lead(engine, server_duration, lead);
            }
            if profiled {
                crate::session::profile::begin(Box::new(|| 0.0), None);
            }
            if let Some(phase) = phase {
                crate::session::luau_profile::set_phase(&phase);
            }
            let started = std::time::Instant::now();
            let stepped = {
                let _scope = crate::session::microprofile::scope(SERVER_STEP);
                crate::session::scheduler::step_one(lua, engine, server_duration)
            };
            let (took, detail) = (started.elapsed().as_secs_f64(), crate::session::profile::finish());
            stepped.map_err(|error| error.to_string())?;
            let end = engine.loopback().ok_or("not a loopback server")?;
            let server_bridge = &end.bridge;
            if !replicate::flush_and_seal(engine, server_bridge) {
                server_bridge.seal(Side::Server);
            }
            if client_steps && !server_bridge.let_go.get() && player_gone(engine, server_bridge) {
                cut(lua, engine, server_bridge).map_err(|error| error.to_string())?;
            }
            Ok((server_gives(engine), split::reply(engine), took, detail))
        })
    });
    let stepped = early.unwrap_or_else(step_client);
    let served = pending.map(|pending| link.waiting(|| pending.wait())).transpose();
    lines.append(&mut link.frame_lines.borrow_mut());
    let served = match served {
        Ok(Some((back, reply, took, detail))) => {
            link.times.borrow_mut().stepped(took, detail);
            lines.extend(link.take_from_server(client, back));
            reply.deliver(client, bridge);
            Ok(())
        }
        Ok(None) => Ok(()),
        Err(error) => Err(error),
    };
    link.release_lines(client, lines);
    stepped?;
    served.map_err(LuaError::message)?;
    if client_steps {
        bridge.seal(Side::Client);
    }
    Ok(())
}

/// Makes an engine on whichever thread it is called on
pub type EngineFactory = std::sync::Arc<dyn Fn(Options) -> Result<Rc<Engine>, String> + Send + Sync>;
/// What a host does to an engine on the engine's own thread, once
pub type EngineSetup = Box<dyn FnOnce(&Rc<Engine>) + Send>;

/// What makes a loopback pair's server on a thread of its own ([`start_threaded`]): the engine factory, and what a host does to the
/// server's engine before its scripts start ([`start_server`]'s `setup`)
pub struct ThreadedServer {
    pub new_engine: EngineFactory,
    pub setup: EngineSetup,
}

/// Whether a pair started now would step its server on a thread of its own: R_ENGINE_LOOPBACK_THREADS=1 and a pair of one client
/// that steps ahead (R_ENGINE_LOOPBACK_CLIENT_LATENCY above `latency`); a host checks it before it starts the server
pub fn threads_wanted(options: &Options, latency: u32) -> bool {
    options.roster.is_empty() && bridge::crosses() && Bridge::new(latency).ahead()
}

/// [`start_server`] on a thread of its own ([`thread::EngineThread`]): the server's engine made there by the factory, `setup` run on
/// it, the project mounted as a server run mounts it. [`link_threaded`] links it to its client.
pub fn start_threaded(server: ThreadedServer, options: &Options, spec: &crate::session::mount::ProjectSpec) -> Result<thread::EngineThread, String> {
    // (the client's VM, made on this thread: as the server's, which start_server makes on its own)
    own_hash_ids();
    let (options, spec) = (options.clone(), spec.clone());
    let ThreadedServer { new_engine, setup } = server;
    thread::EngineThread::spawn("loopback server", move || {
        let setup = RefCell::new(Some(setup));
        start_server(&*new_engine, &options, &spec, &|engine| {
            if let Some(setup) = setup.borrow_mut().take() {
                setup(engine);
            }
        })
    })
}

/// [`link`] of a server on a thread of its own ([`start_threaded`]) and a started client: each side's endpoint, remote methods and
/// bridge made on its own thread ([`Bridge::split`]), the server's player made there, named as the client's own player; the server's
/// lines reach the client's list at each boundary ([`Link::on_server`])
pub fn link_threaded(server: thread::EngineThread, client_lua: &Lua, client: &Rc<Engine>, spec: Spec) -> Result<(), String> {
    let bridge = Rc::new(Bridge::new(spec.latency));
    if !bridge.ahead() {
        return Err("a loopback server on a thread of its own needs a pair that steps ahead (R_ENGINE_LOOPBACK_CLIENT_LATENCY above its latency)".into());
    }
    if spec.record_server {
        return Err("a recording of the server's side (--record-side server) needs the server on the client's thread".into());
    }
    bridge.set_split(true);
    client.state.borrow_mut().ownership.receive_buffer = spec.receive_buffer;
    let client_player = client.world().local_player.ok_or("the client has no local player")?;
    let name = client.state.borrow().dom.at(client_player).name.as_bytes().to_vec();
    let server_player = server.call(move |lua, engine| link_server_side(lua, engine, spec, name, client_player))?;
    *client.loopback.borrow_mut() = Some(Rc::new(Endpoint::new(Side::Client, &bridge)));
    if client.options.physics {
        client.state.borrow_mut().ownership.client = Some(Rc::downgrade(&bridge));
    }
    client.state.borrow_mut().output.side = Some(Side::Client.name());
    remotes::install(client_lua, client, Side::Client).map_err(|error| error.to_string())?;
    bridge.player.set(Some((server_player, client_player)));
    bridge.ids.borrow_mut().pair_both(server_player, client_player);
    crate::session::services::players::set_loopback_client(&mut client.state.borrow_mut());
    crate::session::services::tools::set_loopback_client(&mut client.state.borrow_mut(), bridge.clone());
    let link = Link {
        late_start: RefCell::new(None),
        late: std::cell::Cell::new(0),
        others: Vec::new(),
        other_bridges: Vec::new(),
        server: Server::Thread(server),
        server_bridge: bridge.clone(),
        bridge,
        record: std::cell::Cell::new(None),
        in_frame: std::cell::Cell::new(false),
        frame_lines: Default::default(),
        waits: std::cell::Cell::new(0),
        times: Default::default(),
    };
    *client.peer.borrow_mut() = Some(Box::new(link));
    Ok(())
}

/// The server's side of [`link_threaded`], on its thread: its bridge, endpoint and remote methods, the order its containers' lists
/// take, and the client's player as the server's (named `name`, identified by its client profile), waiting for the join
fn link_server_side(lua: &Lua, server: &Rc<Engine>, spec: Spec, name: Vec<u8>, client_player: InstanceId) -> Result<InstanceId, String> {
    let bridge = Rc::new(Bridge::new(spec.latency));
    bridge.set_split(true);
    server.state.borrow_mut().ownership.receive_buffer = spec.receive_buffer;
    *server.loopback.borrow_mut() = Some(Rc::new(Endpoint::new(Side::Server, &bridge)));
    server.state.borrow_mut().output.side = Some(Side::Server.name());
    // (what it wrote before the link stays its own: link's forward starts at the link)
    server.state.borrow_mut().output.keep_own_lines();
    remotes::install(lua, server, Side::Server).map_err(|error| error.to_string())?;
    replicate::install_ranks(server, &bridge);
    let profile = server.options.profile.clone();
    let server_player = {
        let reflection = &server.reflection;
        let mut state = server.state.borrow_mut();
        let class = reflection.class_id("Player").ok_or("no Player class")?;
        let player = core::create_named_str(&mut state, reflection, class, crate::session::value::Str::new(&name));
        crate::session::lua::globals::set_identity(&mut state, reflection, player, &profile);
        state.dom.pin(player);
        player
    };
    bridge.player.set(Some((server_player, client_player)));
    bridge.ids.borrow_mut().pair_both(server_player, client_player);
    crate::session::services::tools::client_joined(&mut server.state.borrow_mut(), server_player);
    Ok(server_player)
}

/// [`join`] of a pair whose server is on a thread of its own: the server's part in one call (its connection opened, its player in
/// Players, the join's copy read and its hooks installed: replicate.rs read_join), then the client's copy made of it
fn join_threaded(client: &Rc<Engine>, link: &Link) -> Result<(), String> {
    let bridge = link.bridge.clone();
    let (server_player, client_player) = bridge.player.get().ok_or("no loopback player")?;
    let read = link.on_server(client, move |lua, server| -> Result<(replicate::SentJoin, bool, u64), String> {
        let end = server.loopback().ok_or("not a loopback server")?;
        if crate::session::services::starting::open(server, server_player) {
            crate::session::scheduler::flush_deferred(lua, server).map_err(|error| error.to_string())?;
        }
        let players = crate::session::services::get_service(server, server.world().game, "Players").map_err(|_| "no Players")?;
        crate::session::lua::instance::set_parent(server, server_player, Some(players)).map_err(|_| "the player cannot join".to_string())?;
        let copy = replicate::read_join(server, &end.bridge, server_player).sent();
        let frames = server.state.borrow().sched.frame;
        end.bridge.joined.set(true);
        end.bridge.joined_at.set(frames);
        Ok((copy, server.default_sounds.get(), frames))
    })?;
    let (copy, default_sounds, frames) = read;
    let quiet = crate::session::scripts::Quiet::enter(&mut client.state.borrow_mut());
    let copy = copy.made(&client.state.borrow());
    let made = replicate::make_join(client, &bridge, client_player, copy);
    quiet.leave(&mut client.state.borrow_mut());
    made?;
    bridge.server_default_sounds.set(default_sounds);
    arrived(client);
    bridge.joined.set(true);
    bridge.joined_at.set(frames);
    Ok(())
}

/// Whether the server's player of the pair has left Players (one parent compare a frame)
fn player_gone(server: &Engine, bridge: &Bridge) -> bool {
    player_gone_in(&server.state.borrow(), bridge)
}

#[inline]
fn player_gone_in(state: &crate::session::State, bridge: &Bridge) -> bool {
    let Some((player, _)) = bridge.player.get() else { return false };
    !crate::session::services::players::in_players(state, player)
}

/// A client is cut off from its server (measured in 0.747 play sessions of one server and four clients, each leaver's client
/// reporting what it saw): the server's calls waiting on the client raise as for a player that left; the client hears
/// nothing more and nothing it sends reaches the server (FireServer returns as ever, an InvokeServer waiting or made later never
/// returns); it keeps stepping, its scripts and frames running as a real client's go on at 60 Hz with no server, and its
/// output still goes to the run's, whose end is as ever (its length, `@done` from either side). A session's other clients go
/// on as before (clients_leave.luau).
fn cut(server_lua: &Lua, server: &Rc<Engine>, bridge: &Bridge) -> LuaResult<()> {
    let Some(endpoint) = server.loopback() else { return Ok(()) };
    if bridge.let_go.replace(true) {
        return Ok(());
    }
    if !bridge.cut.get() {
        bridge.cut_off();
    }
    remotes::player_left(server_lua, server, &endpoint, bridge)
}

/// A kicked player's connection closed (services/players.rs network_step, on the server): a loopback run's player is cut off at
/// once, so its client hears nothing the server sends from this frame on, its own leave a frame later included (measured: a
/// kicked client heard the server until the frame before its connection closed, then nothing)
pub(crate) fn connection_closed(lua: &Lua, server: &Rc<Engine>, player: InstanceId) -> LuaResult<()> {
    let Some(endpoint) = server.loopback() else { return Ok(()) };
    let link = endpoint.links.borrow().iter().find(|link| link.player.get().is_some_and(|(id, _)| id == player)).cloned();
    match link {
        Some(link) => cut(lua, server, &link),
        None => Ok(()),
    }
}

/// A client that closed its own connection left the server's Players (services/players.rs network_step): the server lets go of it
/// there, its calls waiting on that client raising at the leave: before its deferred PlayerRemoving handlers, after them in a place
/// whose signals are Immediate (both measured)
pub(crate) fn let_go(lua: &Lua, server: &Rc<Engine>, player: InstanceId) -> LuaResult<()> {
    let Some(endpoint) = server.loopback() else { return Ok(()) };
    let link = endpoint.links.borrow().iter().find(|link| link.player.get().is_some_and(|(id, _)| id == player)).cloned();
    match link {
        Some(link) if !link.let_go.replace(true) => remotes::player_left(lua, server, &endpoint, &link),
        _ => Ok(()),
    }
}

/// The receive point of a linked engine's frame (scheduler.rs, a play frame's start: after the legacy wait() resumptions'
/// due times are taken and before them, ahead of PreAnimation): what the other side sealed for this frame applies, in
/// order (a server's from each of its clients in roster order). Changes and events queue deferred work, which runs at the
/// legacy step's flush (after the resumed threads, as measured); a RemoteFunction's callback and an answered call resume now.
/// Nothing due: one compare.
pub(crate) fn receive(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    receive_due(lua, engine)?;
    regions::step(engine);
    Ok(())
}

/// [`receive`]'s messages
fn receive_due(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let work = {
        let guard = engine.loopback.borrow();
        let Some(endpoint) = guard.as_ref() else { return Ok(()) };
        if endpoint.side == Side::Client && !endpoint.bridge.joined.get() {
            return Ok(());
        }
        let due = endpoint.bridge.take_due(endpoint.side, &engine.state.borrow());
        let links_ref = endpoint.links.borrow();
        let count = links_ref.len();
        if let Some(due) = due {
            Some((0, endpoint.clone(), endpoint.bridge.clone(), due, count))
        } else if count > 1 {
            // (idle server frame across several clients: scan links[1..] in one borrow, zero Rc clones unless a link has work)
            let mut hit = None;
            for place in 1..count {
                if let Some(other_due) = links_ref[place].take_due(Side::Server, &engine.state.borrow()) {
                    hit = Some((place, endpoint.clone(), links_ref[place].clone(), other_due, count));
                    break;
                }
            }
            hit
        } else {
            None
        }
    };
    let Some((start, endpoint, bridge, due, count)) = work else { return Ok(()) };
    // (a client's moves while it takes its server's are the server's: services/tools.rs sends none of them back)
    bridge.receiving.set(true);
    let client = endpoint.side == Side::Client;
    let hung = if client { crate::session::world::ownership::hung(engine) } else { None };
    if client {
        crate::session::world::joints::unread::receiving(engine, true);
    }
    let applied = apply_due(lua, engine, &endpoint, &bridge, due);
    if client {
        crate::session::world::ownership::stay(engine, hung);
        crate::session::world::joints::unread::receiving(engine, false);
    }
    bridge.receiving.set(false);
    if endpoint.side == Side::Client {
        crate::session::services::tools::received(engine);
    }
    crate::session::world::sound::hear_called(engine);
    applied?;
    // (a server of several clients: each remaining client's messages, in roster order)
    for place in start + 1..count {
        let next_work = {
            let links_ref = endpoint.links.borrow();
            links_ref.get(place).and_then(|link| link.take_due(Side::Server, &engine.state.borrow()).map(|due| (link.clone(), due)))
        };
        if let Some((link, due)) = next_work {
            apply_due(lua, engine, &endpoint, &link, due)?;
            crate::session::world::sound::hear_called(engine);
        }
    }
    Ok(())
}

fn apply_due(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Rc<Bridge>, due: bridge::Due) -> LuaResult<()> {
    crate::session::world::sound::receiving(engine);
    let client = endpoint.side == Side::Client;
    match due {
        bridge::Due::Owned(mut messages) => apply_owned_slice(lua, engine, endpoint, bridge, &mut messages)?,
        bridge::Due::OwnedShared { mut list, bit } => apply_shared_owned_slice(lua, engine, endpoint, bridge, &mut list, bit)?,
        bridge::Due::Shared { shared, bit } => apply_shared_ref_slice(lua, engine, endpoint, bridge, &shared, bit)?,
        bridge::Due::Batches(batches) => {
            for mut batch in batches {
                if !batch.messages.is_empty() {
                    apply_owned_slice(lua, engine, endpoint, bridge, &mut batch.messages)?;
                }
                if let Some((shared, bit)) = batch.shared {
                    match Rc::try_unwrap(shared) {
                        Ok(mut list) => apply_shared_owned_slice(lua, engine, endpoint, bridge, &mut list, bit)?,
                        Err(shared) => apply_shared_ref_slice(lua, engine, endpoint, bridge, &shared, bit)?,
                    }
                }
                if client {
                    crate::session::world::ownership::place(engine);
                }
            }
            return Ok(());
        }
    }
    if client {
        crate::session::world::ownership::place(engine);
    }
    Ok(())
}

const EMPTY_MSG: bridge::Msg = bridge::Msg::Detach { id: crate::session::InstanceId { index: u32::MAX, generation: u32::MAX } };

fn apply_owned_slice(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Rc<Bridge>, messages: &mut [bridge::Msg]) -> LuaResult<()> {
    use bridge::Msg;
    let client = endpoint.side == Side::Client;
    let mut i = 0;
    while i < messages.len() {
        if client && matches!(messages[i], Msg::Prop { .. }) {
            i = replicate::apply_props_owned_slice(engine, endpoint, messages, i);
            continue;
        }
        // (a run of the server's destroys goes in its order, as one: replicate.rs destroy_run)
        if client && matches!(messages[i], Msg::Destroy { .. }) {
            let mut ids = Vec::new();
            while let Some(&Msg::Destroy { id }) = messages.get(i) {
                ids.push(id);
                i += 1;
            }
            replicate::destroy_run(lua, engine, endpoint, &ids)?;
            continue;
        }
        let message = std::mem::replace(&mut messages[i], EMPTY_MSG);
        i += 1;
        match message {
            Msg::Event { remote, args } => remotes::deliver_event(lua, engine, endpoint, bridge, remote, args)?,
            Msg::Invoke { remote, call, args } => remotes::deliver_invoke(lua, engine, endpoint, bridge, remote, call, args)?,
            Msg::Return { call, result } => remotes::deliver_return(lua, engine, endpoint, bridge, call, result)?,
            Msg::Track(track) => replicate::track(engine, endpoint, bridge, &track),
            Msg::Physics(packet) => crate::session::world::ownership::receive(engine, bridge, endpoint.side, &packet),
            Msg::Camera(camera) => crate::session::world::camera_state::receive(engine, bridge, endpoint.side, *camera),
            Msg::Tool { tool, act } => crate::session::services::tools::from_client(engine, bridge, tool, act),
            Msg::Sound { sound, theirs, act } => replicate::client_sound(engine, endpoint, bridge, sound, theirs, act),
            change => replicate::apply(lua, engine, endpoint, change)?,
        }
    }
    Ok(())
}

/// The run of this client's Destroy messages in a shared list from `from` (the other clients' entries between them passed over):
/// destroyed as one ([`replicate::destroy_run`]); returns where the run ended
fn destroy_run_shared(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, list: &[(u64, bridge::Msg)], bit: u64, from: usize) -> LuaResult<usize> {
    let mut ids = Vec::new();
    let mut i = from;
    while let Some((mask, message)) = list.get(i) {
        if mask & bit == 0 {
            i += 1;
            continue;
        }
        let &bridge::Msg::Destroy { id } = message else { break };
        ids.push(id);
        i += 1;
    }
    replicate::destroy_run(lua, engine, endpoint, &ids)?;
    Ok(i)
}

fn apply_shared_owned_slice(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Rc<Bridge>, list: &mut [(u64, bridge::Msg)], bit: u64) -> LuaResult<()> {
    use bridge::Msg;
    let client = endpoint.side == Side::Client;
    let mut i = 0;
    while i < list.len() {
        if list[i].0 & bit == 0 {
            i += 1;
            continue;
        }
        if client && matches!(list[i].1, Msg::Prop { .. }) {
            i = replicate::apply_props_shared_owned_slice(engine, endpoint, list, bit, i);
            continue;
        }
        if client && matches!(list[i].1, Msg::Destroy { .. }) {
            i = destroy_run_shared(lua, engine, endpoint, list, bit, i)?;
            continue;
        }
        let message = std::mem::replace(&mut list[i].1, EMPTY_MSG);
        i += 1;
        match message {
            Msg::Event { remote, args } => remotes::deliver_event(lua, engine, endpoint, bridge, remote, args)?,
            Msg::Invoke { remote, call, args } => remotes::deliver_invoke(lua, engine, endpoint, bridge, remote, call, args)?,
            Msg::Return { call, result } => remotes::deliver_return(lua, engine, endpoint, bridge, call, result)?,
            Msg::Track(track) => replicate::track(engine, endpoint, bridge, &track),
            Msg::Physics(packet) => crate::session::world::ownership::receive(engine, bridge, endpoint.side, &packet),
            Msg::Camera(camera) => crate::session::world::camera_state::receive(engine, bridge, endpoint.side, *camera),
            Msg::Tool { tool, act } => crate::session::services::tools::from_client(engine, bridge, tool, act),
            Msg::Sound { sound, theirs, act } => replicate::client_sound(engine, endpoint, bridge, sound, theirs, act),
            change => replicate::apply(lua, engine, endpoint, change)?,
        }
    }
    Ok(())
}

fn apply_shared_ref_slice(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Rc<Bridge>, list: &[(u64, bridge::Msg)], bit: u64) -> LuaResult<()> {
    use bridge::Msg;
    let client = endpoint.side == Side::Client;
    let mut i = 0;
    while i < list.len() {
        let (mask, ref message) = list[i];
        if mask & bit == 0 {
            i += 1;
            continue;
        }
        if client && matches!(message, Msg::Prop { .. }) {
            i = replicate::apply_props_shared_ref_slice(engine, endpoint, list, bit, i);
            continue;
        }
        if client && matches!(message, Msg::Destroy { .. }) {
            i = destroy_run_shared(lua, engine, endpoint, list, bit, i)?;
            continue;
        }
        i += 1;
        match message {
            Msg::Event { remote, args } => remotes::deliver_event_ref(lua, engine, endpoint, bridge, *remote, args)?,
            Msg::Invoke { remote, call, args } => remotes::deliver_invoke_ref(lua, engine, endpoint, bridge, *remote, *call, args)?,
            Msg::Return { call, result } => remotes::deliver_return_ref(lua, engine, endpoint, bridge, *call, result.as_deref().map_err(String::as_str))?,
            Msg::Track(track) => replicate::track(engine, endpoint, bridge, track),
            Msg::Physics(packet) => crate::session::world::ownership::receive(engine, bridge, endpoint.side, packet),
            Msg::Camera(camera) => crate::session::world::camera_state::receive(engine, bridge, endpoint.side, **camera),
            &Msg::Tool { tool, act } => crate::session::services::tools::from_client(engine, bridge, tool, act),
            &Msg::Sound { sound, theirs, act } => replicate::client_sound(engine, endpoint, bridge, sound, theirs, act),
            change => replicate::apply_ref(lua, engine, endpoint, change)?,
        }
    }
    Ok(())
}

/// A user id as JSON: a whole number as an integer
fn id_json(id: f64) -> serde_json::Value {
    if id.fract() == 0.0 && id.abs() < 9.007199254740992e15 { serde_json::json!(id as i64) } else { serde_json::json!(id) }
}

/// The line a summary reports of a loopback run (`summary.loopback`): its latency, the frame the player joined at, the
/// messages each way and what replicated. A session of several clients adds `clients`, each client's (its player's user id,
/// the server frame it joined at or null, its messages each way and what it was sent), the top-level counts their sums.
pub fn summary(engine: &Engine) -> Option<serde_json::Value> {
    let endpoint = engine.loopback()?;
    let bridge = &endpoint.bridge;
    let peer = engine.peer.borrow();
    let others: Vec<(f64, Rc<Bridge>)> = peer.as_ref().map_or_else(Vec::new, |link| link.others.iter().zip(&link.other_bridges).map(|(other, bridge)| (other.engine.options.profile.identity.user_id(), bridge.clone())).collect());
    let stats = *bridge.stats.borrow();
    if others.is_empty() {
        return Some(serde_json::json!({
            "latency": bridge.latency,
            "joinedAt": bridge.joined_at.get(),
            "toClient": { "messages": stats.messages[Side::Server.index()] },
            "toServer": { "messages": stats.messages[Side::Client.index()] },
            "replicated": { "created": stats.created, "writes": stats.writes },
        }));
    }
    let mut total = bridge::Stats::default();
    let mut clients = Vec::with_capacity(others.len() + 1);
    for (user_id, link) in std::iter::once((engine.options.profile.identity.user_id(), bridge.clone())).chain(others) {
        let stats = *link.stats.borrow();
        total.messages[0] += stats.messages[0];
        total.messages[1] += stats.messages[1];
        total.created += stats.created;
        total.writes += stats.writes;
        clients.push(serde_json::json!({
            "userId": id_json(user_id),
            "joinedAt": if link.joined.get() { serde_json::json!(link.joined_at.get()) } else { serde_json::Value::Null },
            "toClient": { "messages": stats.messages[Side::Server.index()] },
            "toServer": { "messages": stats.messages[Side::Client.index()] },
            "replicated": { "created": stats.created, "writes": stats.writes },
        }));
    }
    Some(serde_json::json!({
        "latency": bridge.latency,
        "joinedAt": bridge.joined_at.get(),
        "toClient": { "messages": total.messages[Side::Server.index()] },
        "toServer": { "messages": total.messages[Side::Client.index()] },
        "replicated": { "created": total.created, "writes": total.writes },
        "clients": clients,
    }))
}
