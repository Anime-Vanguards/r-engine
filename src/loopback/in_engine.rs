//! What the crate `engine` has of `loopback`, which itself is in `sync`

use super::*;
use crate::luau::prelude::*;
use rustc_hash::FxHashSet;
use std::cell::RefCell;
use std::rc::Rc;

/// What a linked engine holds ([`Engine::loopback`]): its side, the bridge, and the calls its scripts wait on.
pub struct Endpoint {
    pub side: Side,
    pub bridge: Rc<Bridge>,
    /// This side's remote state: its callers waiting for an answer, events waiting for a handler (remotes.rs)
    pub remotes: remotes::Remotes,
    /// The Studio-only instances this side made of the place's snapshot after the join (lazy.rs)
    pub lazy: std::cell::RefCell<lazy::Lazy>,
    /// Its connections: a server's, one a client, in roster order (the first is `bridge`); a client's, its own
    pub links: RefCell<Vec<Rc<Bridge>>>,
    /// A server of several clients: per-instance visibility masks across all clients (replicate.rs [`HiddenTable`])
    #[doc(hidden)]
    pub hidden: RefCell<replicate::HiddenTable>,
    /// Persistent parent-to-mask view cache across server frames (replicate.rs [`Views`]), allocated on first routed flush
    #[doc(hidden)]
    pub views: RefCell<Option<Box<replicate::Views>>>,
    /// A streaming place's client: PersistentLoaded to come, and whether its character is in a region it has (regions.rs)
    #[doc(hidden)]
    pub regions: RefCell<Option<regions::Regions>>,
    /// A client's: the server's models persistent for its player (regions.rs told; the server's ids)
    #[doc(hidden)]
    pub persistent: RefCell<FxHashSet<InstanceId>>,
}

impl Endpoint {
    #[doc(hidden)]
    pub fn new(side: Side, bridge: &Rc<Bridge>) -> Endpoint {
        Endpoint {
            side,
            bridge: bridge.clone(),
            remotes: Default::default(),
            lazy: Default::default(),
            links: RefCell::new(vec![bridge.clone()]),
            hidden: Default::default(),
            views: RefCell::new(None),
            regions: RefCell::new(None),
            persistent: Default::default(),
        }
    }
}

/// What starts a client that joined a session in progress ([`set_late_start`]): given its VM and engine, after its join's copy
pub type LateStart = Box<dyn Fn(&Lua, &Rc<Engine>) -> Result<(), String>>;

/// What the client engine holds ([`Engine::peer`]): the server it is linked to, and in a session of several clients the others.
pub struct Link {
    /// What starts a client that joins the session in progress ([`join_late`], [`set_late_start`]): its harness's part or the place's
    /// own client scripts. None: the place's own client scripts ([`boot`]). Dropped before the clients
    #[doc(hidden)]
    pub late_start: RefCell<Option<LateStart>>,
    /// How many of the session's other clients join it in progress and have not joined yet (a roster entry's `joinAt`)
    #[doc(hidden)]
    pub late: std::cell::Cell<u32>,
    /// The session's other clients (a roster's after the first), in roster order (dropped before the server)
    pub others: Vec<Emulator>,
    /// The bridges of `others`, in roster order (avoids per-frame `loopback()` borrows and `Rc` clones in [`step_pair`])
    #[doc(hidden)]
    pub other_bridges: Vec<Rc<Bridge>>,
    pub server: Server,
    pub bridge: Rc<Bridge>,
    /// The server's bridge: `bridge` itself, or in a pair that steps ahead the server's own ([`Bridge::split`])
    pub server_bridge: Rc<Bridge>,
    /// The client a recording samples, by its player's user id (`--record-side client:<userId>`; none: this one, or the server)
    pub record: std::cell::Cell<Option<f64>>,
    /// A server on a thread of its own: the client is stepping its frame ([`Link::on_server`])
    #[doc(hidden)]
    pub in_frame: std::cell::Cell<bool>,
    /// The lines the server wrote in calls during the client's frame, which go into the list with the server's frame's
    #[doc(hidden)]
    pub frame_lines: RefCell<Vec<crate::output::Entry>>,
    /// The client's calls to a server on a thread of its own that waited for the server's frame to end (a bundle frame's: lazy.rs
    /// import_on_server), since the host last took them ([`Engine::take_server_waits`])
    #[doc(hidden)]
    pub waits: std::cell::Cell<u32>,
    /// What the server took since the host last took it ([`Engine::take_server_times`])
    #[doc(hidden)]
    pub times: RefCell<ServerTimes>,
}

/// A link's server: on the client's thread, or on a thread of its own (R_ENGINE_LOOPBACK_THREADS=1, [`start_threaded`]), where only
/// calls reach it ([`Engine::with_server`])
pub enum Server {
    Here(Emulator),
    Thread(thread::EngineThread),
}

impl Server {
    /// The server, when it is on this thread
    pub fn here(&self) -> Option<&Emulator> {
        match self {
            Server::Here(here) => Some(here),
            Server::Thread(_) => None,
        }
    }
}

impl Engine {
    /// The endpoint of a linked engine (either side of a loopback run)
    #[inline]
    pub fn loopback(&self) -> Option<Rc<Endpoint>> {
        self.loopback.borrow().clone()
    }

    /// A loopback run's server as a client engine reaches it: its VM and engine (handles: nothing stays borrowed). The first
    /// client holds it; another client of a session reaches it through its bridge. None means there is no server: one on a thread
    /// of its own is reached by calls alone ([`Engine::with_server`]), and asking for it here is a mistake of the caller's, which
    /// would go on as if the client had none (a recorder did, and the renderer drew a place in its own default light). Debug
    /// builds stop at it; a release build says so in the Output, once.
    pub fn peer_server(&self) -> Option<(Lua, Rc<Engine>)> {
        if let Some(link) = self.peer.borrow().as_ref() {
            let Some(here) = link.server.here() else {
                debug_assert!(false, "a loopback client asked for its server here, which is on a thread of its own: Engine::with_server");
                static SAID: std::sync::Once = std::sync::Once::new();
                SAID.call_once(|| {
                    let said = "r-engine: something asked for the loopback server on the client's thread, but it is on a thread of its own: what it needed is missing";
                    // (the caller may hold the state)
                    if self.state.try_borrow_mut().is_ok() { self.output("error", said, None) } else { eprintln!("{said}") }
                });
                return None;
            };
            return Some((here.lua.weak().try_upgrade()?, here.engine.clone()));
        }
        let endpoint = self.loopback.borrow();
        let endpoint = endpoint.as_ref().filter(|endpoint| endpoint.side == Side::Client)?;
        let server = endpoint.bridge.server.borrow();
        let (lua, engine) = server.as_ref()?;
        Some((lua.try_upgrade()?, engine.upgrade()?))
    }

    /// [`Emulator::run`] on a loopback run's server, this engine its client
    #[inline]
    pub fn run_on_server(&self, name: &str, source: &str) -> Result<crate::lua::globals::Call, String> {
        unsafe extern "Rust" {
            #[link_name = "r_engine_door_Engine_run_on_server"]
            static DOOR: EngineRunOnServer;
        }
        // SAFETY: the static of this name in src/loopback/in_services.rs has this type, and every program with r-engine links it
        (unsafe { DOOR })(self, name, source)
    }

    /// A loopback session's other clients, in roster order (a roster's after the first; none in a run of one client): handles
    /// of their VMs and engines
    pub fn other_clients(&self) -> Vec<(Lua, Rc<Engine>)> {
        let peer = self.peer.borrow();
        peer.as_ref().map_or_else(Vec::new, |link| link.others.iter().filter_map(|other| Some((other.lua.weak().try_upgrade()?, other.engine.clone()))).collect())
    }
}

/// What [`Engine::run_on_server`] is behind its door (its body: src/loopback/in_services.rs)
#[doc(hidden)]
pub type EngineRunOnServer = fn(&Engine, &str, &str) -> Result<crate::lua::globals::Call, String>;

/// A split pair's client closed its own connection (its Kick of itself) in the frame that just ended: the server takes it now, as an
/// unsplit pair's takes it at the call ([`kicked_itself`])
#[doc(hidden)]
pub fn closed_by_client(server: &Engine, server_bridge: &Bridge) {
    if let Some((player, _)) = server_bridge.player.get() {
        crate::services::players::kicked_itself(&mut server.state.borrow_mut(), player, server_bridge.latency);
    }
}

/// What a server on a thread of its own hands its client at a boundary: what its side sealed, paired and set, what it made of the
/// snapshot since the last one, and the lines it wrote
#[doc(hidden)]
pub struct FromServer {
    departure: bridge::SentDeparture,
    fresh: Vec<(InstanceId, (InstanceId, u32))>,
    lines: Vec<crate::output::Entry>,
    labels: Vec<Option<String>>,
}

/// What a client hands its server on a thread of its own at a boundary
#[doc(hidden)]
pub struct FromClient {
    departure: bridge::SentDeparture,
    fresh: Vec<(InstanceId, (InstanceId, u32))>,
}

impl Link {
    /// The client's side of a boundary, handed over ([`FromClient`])
    #[doc(hidden)]
    pub fn hand_over(&self, client: &Engine) -> FromClient {
        FromClient { departure: self.bridge.depart(Side::Client).sent(), fresh: client.loopback().map(|end| lazy::take_fresh(&end)).unwrap_or_default() }
    }

    /// The server's side of a boundary taken in by the client; its lines, for the client's list
    #[doc(hidden)]
    pub fn take_from_server(&self, client: &Engine, from: FromServer) -> Vec<crate::output::Entry> {
        self.bridge.arrive(from.departure.arrived());
        if let Some(end) = client.loopback() {
            lazy::take_other(&end, from.fresh);
        }
        self.bridge.server_labels.borrow_mut().extend(from.labels);
        from.lines
    }

    /// The client's thread waiting for its server's: the time is the client's wait in every capture of it, not that of the script or the
    /// engine's step that comes next (`serverWait` in the frame's parts and in the MicroProfiler's lane, `(r-engine engine step: server
    /// wait)` in the Luau profile, [`Engine::take_server_times`])
    #[doc(hidden)]
    pub fn waiting<R>(&self, wait: impl FnOnce() -> R) -> R {
        let started = std::time::Instant::now();
        crate::profile::enter("serverWait");
        let answer = crate::luau_profile::engine_step("server wait", wait);
        crate::profile::leave();
        self.times.borrow_mut().wait += started.elapsed().as_secs_f64();
        answer
    }

    /// Runs `f` on the server: at once when it is on this thread, else as a call to its thread. Between frames the call is a boundary
    /// of the pair: the client hands over what it changed first, so the server reads it as at the frame's end, and what the server
    /// changed reaches the client as the call returns, its lines in the client's list. During the client's frame (a look into a
    /// bundle of its server's, lazy.rs) the call waits for the server's frame to end and hands nothing over: the client reads the
    /// server after its frame, as when the two step one after the other; the server's lines go in with its frame's.
    #[doc(hidden)]
    pub fn on_server<R: Send + 'static>(&self, client: &Engine, f: impl FnOnce(&Lua, &Rc<Engine>) -> R + Send + 'static) -> R {
        let Server::Thread(thread) = &self.server else {
            let Server::Here(here) = &self.server else { unreachable!() };
            return f(&here.lua, &here.engine);
        };
        if self.in_frame.get() {
            self.waits.set(self.waits.get() + 1);
            let (answer, (lines, labels)) = self.waiting(|| {
                thread.call(move |lua, server| {
                    let answer = f(lua, server);
                    (answer, server.state.borrow_mut().output.take_lines())
                })
            });
            self.frame_lines.borrow_mut().extend(lines);
            self.bridge.server_labels.borrow_mut().extend(labels);
            return answer;
        }
        let from = self.hand_over(client);
        let (answer, back) = self.waiting(|| {
            thread.call(move |lua, server| {
                server_takes(server, from);
                let answer = f(lua, server);
                (answer, server_gives(server))
            })
        });
        let lines = self.take_from_server(client, back);
        self.release_lines(client, lines);
        answer
    }

    #[doc(hidden)]
    pub fn release_lines(&self, client: &Engine, lines: Vec<crate::output::Entry>) {
        client.state.borrow_mut().output.release_with_labels(lines, self.bridge.server_labels.take());
    }
}

/// On a server's own thread: what its client handed over taken in (a client that closed its own connection: the server takes its Kick)
#[doc(hidden)]
pub fn server_takes(server: &Engine, from: FromClient) {
    let Some(end) = server.loopback() else { return };
    if end.bridge.arrive(from.departure.arrived()) {
        closed_by_client(server, &end.bridge);
    }
    lazy::take_other(&end, from.fresh);
}

/// On a server's own thread: what it hands its client at a boundary
#[doc(hidden)]
pub fn server_gives(server: &Engine) -> FromServer {
    let (lines, labels) = server.state.borrow_mut().output.take_lines();
    let end = server.loopback().expect("a linked server has its endpoint until its thread's last call");
    FromServer { departure: end.bridge.depart(Side::Server).sent(), fresh: lazy::take_fresh(&end), lines, labels }
}

impl Engine {
    /// Runs `f` on a loopback client's server, on the server's thread when it has one of its own (R_ENGINE_LOOPBACK_THREADS=1): a host's
    /// reads and writes of the server go through here ([`Link::on_server`]). None for an engine that is no loopback client.
    pub fn with_server<R: Send + 'static>(&self, f: impl FnOnce(&Lua, &Rc<Engine>) -> R + Send + 'static) -> Option<R> {
        if let Some(link) = self.peer.borrow().as_ref() {
            return Some(link.on_server(self, f));
        }
        let (lua, server) = self.peer_server()?;
        Some(f(&lua, &server))
    }

    /// The times this loopback client's frames waited for its server on a thread of its own since the last take (a look into a
    /// bundle of its server's during the client's step: [`Link::on_server`]); 0 for any other engine. A frame with any is a bundle frame.
    pub fn take_server_waits(&self) -> u32 {
        self.peer.borrow().as_ref().map_or(0, |link| link.waits.replace(0))
    }

    /// What this loopback client's server took since the last take, and how long the client waited for it ([`ServerTimes`]); nothing for
    /// any other engine
    pub fn take_server_times(&self) -> ServerTimes {
        self.peer.borrow().as_ref().map(|link| link.times.take()).unwrap_or_default()
    }

    /// Whether this loopback client's server steps on a thread of its own
    pub fn server_threaded(&self) -> bool {
        self.peer.borrow().as_ref().is_some_and(|link| matches!(link.server, Server::Thread(_)))
    }
}

/// Releases the Lua values a linked engine's endpoint holds (the threads waiting on a call), before its VM goes
/// ([`Emulator`]'s drop); the first client's also releases the server's and the session's other clients'.
pub fn release(engine: &Engine) {
    if let Some(endpoint) = engine.loopback.borrow_mut().take() {
        endpoint.remotes.release();
    }
    if let Some(link) = engine.peer.borrow().as_ref() {
        for other in &link.others {
            release(&other.engine);
        }
        if let Some(here) = link.server.here() {
            release(&here.engine);
        }
    }
}
