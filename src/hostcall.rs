//! `Context.HostCall(Request)`: a harness talks to the program that started r-engine while the run goes on (public issue 83). A tool
//! that drives runs from outside (it sends the harness the work to do, answers its requests for files or processes, takes its
//! results) needs that in the middle of a run, where `--context` comes only at the start and the summary only at the end.
//!
//! The launcher listens on a loopback port and starts r-engine with two variables: [`ADDRESS_VAR`] (`127.0.0.1:<port>` or
//! `[::1]:<port>`) and [`TOKEN_VAR`] (a secret r-engine sends first, so the host knows it talks to the r-engine it started). r-engine reads
//! both once, at the start of the process, and takes them out of its environment then ([`take_environment`]): no process r-engine
//! starts, and nothing that reads the environment later (a Lune script's `process.env`, a service's key), sees them.
//!
//! - **Who has it.** Only a harness's `Context` (record/run.rs `context_table`), in `r-engine run` and `r-engine record` (each job of a
//!   `--batch`, both sides of a loopback pair and each client of a roster), and only when both variables are set. Game scripts,
//!   Actors and replication never get it: the harness decides what crosses, and the runner holds the harness's Prepare and Run as
//!   it loads them, so game code that reaches the harness's module cannot redirect the Context to a function of its own. Nothing
//!   runs the harness a second time while it talks to a host: a `--service` client with one runs the command itself, a profile's
//!   CPU pass and a recording's timing check are skipped, and a `--batch` runs its jobs one at a time, in their order.
//! - **The address.** A numeric loopback address and a port, written plainly, nothing else: 127.0.0.0/8 or `::1`, never a host
//!   name (nothing is looked up), `0.0.0.0`, another machine's address, an IPv4-mapped form (`[::ffff:127.0.0.1]`), a scope, a port
//!   with leading zeros. Anything else, or one variable without the other, fails the command at its start ([`parse_address`]); the
//!   message names the variable and the form it takes, never the value (a token put there by mistake is not printed).
//! - **The wire** (issue 83's tool's): one TCP connection a process, dialled on the first call. Every message either way is a
//!   frame: its length as 4 bytes, little-endian, then that many bytes. The first frame on the connection is the token, answered by
//!   nothing; then each call sends its request as a frame and reads one frame back, its reply, which becomes the call's string (any
//!   bytes). The host sends nothing unasked: what it sends past a reply is read as the next call's reply.
//! - **Limits.** A request or reply is at most [`MAX_FRAME`] bytes (64 MiB). A longer request raises before anything is sent;
//!   a reply whose length says more raises before any of it is read, and ends the session. The reply's buffer starts at
//!   [`FIRST_RESERVE`] and grows as its bytes come, so a length that promises more than the host sends costs only what it sent.
//! - **Failures raise, at the harness's call** (`Context.HostCall: ...`, which a `pcall` catches), and nothing that fails hangs
//!   the run or ends r-engine. What the call refused before it sent a byte (a request that is not a string or is over the limit, a
//!   deadline that came while it waited for its turn) leaves the connection as it was. A failure of the connection itself (a
//!   refused dial or one that reached r-engine itself, a host that closes it, a broken connection, a reply over the limit, a cap that
//!   came in the middle of an exchange) ends the session: every later call raises that it is gone, and r-engine never dials again,
//!   since nothing proves that a later listener on the port is the host (it would get the token and the requests). Whether the
//!   host acted on a request whose reply was lost is unknown; the launcher starts a new run, with a new token, to go on.
//! - **A host that never answers.** The call waits: a slow host is no error, however slow, because a timeout of its own would
//!   make a run's result depend on the host's speed. What bounds it is the run's own wall-clock cap, from the call's start to its
//!   end (its turn, the dial, each read and write: [`Link::call`]): the process's cap (watchdog.rs `cap_run`: `--max-wall-seconds`,
//!   `R_ENGINE_MAX_WALL_SECONDS`, by default 10 minutes plus 20 s a virtual second) ends a blocked process with exit 124, and a run's
//!   own deadline (each `--batch` job has one, by the same rule) ends the call with an error and the run with 124; and the parent
//!   watch.
//! - **Determinism.** The call blocks the thread the run steps on: no thread resumes, no frame steps (neither does the other
//!   side of a loopback pair or another client) and the virtual clock stands while it waits, so a run reads the same for the same
//!   replies however long the host takes (LogService's timestamps, the one clock a script reads that was the machine's, are the
//!   run's own in a run with a host: lib.rs `log_line`). The wait is no script work: the work clock charges the call as any call
//!   into the engine, the watchdog's host-time looks are given back the time the thread was blocked in it, less the CPU time the
//!   call took ([`Called::blocked`], watchdog.rs `refund`), and the thread's CPU time, which the backstop reads, does not move
//!   while it is blocked.
//! - **Calls are serialized.** A call holds the thread it is made on, so no other coroutine of the run runs until it returns: a
//!   second call is made only after the first has its reply. Calls from other threads take turns on the connection.
//! - **The token** is kept here alone. It is sent as the first frame of the connection and nowhere else: no message, log,
//!   summary, recording or profile has it, and this module has no `Debug` that could print it (the process's memory holds it, so a
//!   dump of the process would).

use std::{
    ffi::OsString,
    io::{ErrorKind, Read, Write},
    net::{IpAddr, SocketAddr, TcpStream},
    sync::{Condvar, Mutex, MutexGuard, OnceLock},
    time::{Duration, Instant},
};

/// The variable that names the host: the numeric loopback `ip:port` it listens on
pub(crate) const ADDRESS_VAR: &str = "R_ENGINE_HOST_CALL";

/// The variable that holds the token r-engine sends first on the connection
pub(crate) const TOKEN_VAR: &str = "R_ENGINE_HOST_TOKEN";

/// The longest request or reply, in bytes (64 MiB): far past a file, a stream's chunk or a JSON message a harness passes, and
/// small enough that a reply this long is a harness's choice, not a length prefix gone wrong
#[doc(hidden)]
pub const MAX_FRAME: usize = 64 << 20;

/// What a reply's buffer reserves before its bytes come (64 KiB); it grows as they come
pub(crate) const FIRST_RESERVE: usize = 64 << 10;

/// A request this short goes out in one write with the bytes before it (the token's frame, its length)
const ONE_WRITE: usize = 4 << 10;

/// How long a dial waits for the host to take the connection (a loopback port answers at once; Windows retries a refused one for
/// about 2 s before it reports it)
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How far before its timeout a socket's wait may end on the run's clock. Windows ends one up to about half a millisecond early
/// (about one read in a hundred on a fresh connection, measured on Windows 11); the slack allows a whole tick of its timer at
/// the default resolution (15.625 ms). A read or write armed with the time left that timed out this near the deadline timed
/// out at it
const TIMER_SLACK: Duration = Duration::from_millis(16);

/// The host the process talks to, once [`take_environment`] read it (`None`: no host, or a command that has none)
static HOST: OnceLock<Option<Link>> = OnceLock::new();

/// What [`take_environment`] came to the first time: a later call reports it again (an error stays one)
static TAKEN: OnceLock<Result<(), String>> = OnceLock::new();

/// A host: where it listens, the token, and the session (calls take turns on it)
#[doc(hidden)]
pub struct Link {
    address: SocketAddr,
    token: Vec<u8>,
    session: Mutex<Session>,
    /// Wakes a call waiting for its turn when the call in progress ends
    turn: Condvar,
}

/// The link between calls
#[derive(Default)]
#[doc(hidden)]
pub struct Session {
    /// A call is in progress (on another thread), and holds the connection
    busy: bool,
    /// The connection, once dialled
    #[doc(hidden)]
    pub connection: Option<Connection>,
    /// Why the session ended (its connection failed or was lost): every later call raises it, and nothing dials again
    #[doc(hidden)]
    pub lost: Option<String>,
}

#[doc(hidden)]
pub struct Connection {
    #[doc(hidden)]
    pub stream: TcpStream,
    /// The token went out on it
    #[doc(hidden)]
    pub greeted: bool,
    /// Its reads and writes have a timeout set (a call with a deadline set one; a call without clears it)
    #[doc(hidden)]
    pub timed: bool,
}

/// Why a call failed: the message the harness's call raises (after `Context.HostCall: `), and whether the run's wall-clock cap
/// ended the wait
#[derive(Debug, PartialEq, Eq)]
#[doc(hidden)]
pub struct Failure {
    #[doc(hidden)]
    pub message: String,
    #[doc(hidden)]
    pub capped: bool,
}

impl Failure {
    #[doc(hidden)]
    pub fn new(message: String) -> Failure {
        Failure { message, capped: false }
    }
}

/// What a call came to, and how long its thread was blocked in it: waiting for its turn, for the dial, and inside the socket's
/// reads and writes (the time the watchdog is given back: watchdog.rs `refund`)
#[doc(hidden)]
pub struct Called {
    #[doc(hidden)]
    pub result: Result<Vec<u8>, Failure>,
    #[doc(hidden)]
    pub blocked: Duration,
}

/// Reads [`ADDRESS_VAR`] and [`TOKEN_VAR`] once, at the start of the process, and takes both out of its environment, so no
/// process r-engine starts (and nothing that reads the environment later) sees them. With `use_them` (`r-engine run`, `r-engine record`) the
/// process's runs get `Context.HostCall` when both are set (an empty one is unset); what is wrong with them is the error, which
/// the command fails with before it starts. Other commands only take them out. A second call is an error: the variables are gone.
///
/// # Safety
/// It changes the process's environment: call it before the process starts a thread (the `r-engine` binary's `main` does, first).
pub unsafe fn take_environment(use_them: bool) -> Result<(), String> {
    if let Some(taken) = TAKEN.get() {
        return Err(match taken {
            Ok(()) => format!("{ADDRESS_VAR} and {TOKEN_VAR} were read already: r-engine reads them once, as it starts"),
            Err(error) => error.clone(),
        });
    }
    let (address, token) = (std::env::var_os(ADDRESS_VAR), std::env::var_os(TOKEN_VAR));
    if address.is_some() || token.is_some() {
        // SAFETY: the caller's: no other thread reads or writes the environment yet
        unsafe {
            std::env::remove_var(ADDRESS_VAR);
            std::env::remove_var(TOKEN_VAR);
        }
    }
    let outcome = match if use_them { setting(address, token) } else { Ok(None) } {
        Ok(host) => {
            let _ = HOST.set(host.map(|(address, token)| Link::new(address, token)));
            Ok(())
        }
        Err(error) => {
            let _ = HOST.set(None);
            Err(error)
        }
    };
    TAKEN.get_or_init(|| outcome).clone()
}

/// Whether this process's runs have `Context.HostCall`
#[doc(hidden)]
pub fn configured() -> bool {
    HOST.get().is_some_and(Option::is_some)
}

/// What the two variables' values say: the host's address and the token, none (neither set), or what is wrong (never quoting
/// either value)
#[doc(hidden)]
pub fn setting(address: Option<OsString>, token: Option<OsString>) -> Result<Option<(SocketAddr, Vec<u8>)>, String> {
    let (address, token) = (address.filter(|value| !value.is_empty()), token.filter(|value| !value.is_empty()));
    match (address, token) {
        (None, None) => Ok(None),
        (Some(_), None) => Err(format!("{ADDRESS_VAR} is set without {TOKEN_VAR}: Context.HostCall needs both (or neither)")),
        (None, Some(_)) => Err(format!("{TOKEN_VAR} is set without {ADDRESS_VAR}: Context.HostCall needs both (or neither)")),
        (Some(address), Some(token)) => {
            let address = address.into_string().map_err(|_| format!("{ADDRESS_VAR} is not text: {EXPECTED} expected"))?;
            let address = parse_address(&address)?;
            let token = token.into_string().map_err(|_| format!("{TOKEN_VAR} is not text"))?.into_bytes();
            if token.len() > MAX_FRAME {
                return Err(format!("{TOKEN_VAR} is longer than a frame may be ({MAX_FRAME} bytes)"));
            }
            Ok(Some((address, token)))
        }
    }
}

/// The form [`ADDRESS_VAR`] takes, as its errors say it
const EXPECTED: &str = "a numeric loopback address and port, 127.x.y.z:<port> or [::1]:<port> (host names are not looked up)";

/// [`ADDRESS_VAR`]'s value as the address r-engine dials: a numeric IPv4 loopback address (127.0.0.0/8) or `[::1]`, with a port
/// other than 0, written as the address writes itself. A host name (nothing is looked up), `0.0.0.0`, another address, an
/// IPv4-mapped one (`[::ffff:127.0.0.1]`), an IPv6 scope (`%0` included), a port with leading zeros, a missing port and anything
/// that is not exactly an address and a port are refused. The errors name the variable, never its value (a token set there by
/// mistake is not printed); one that parsed says how to write it.
#[doc(hidden)]
pub fn parse_address(text: &str) -> Result<SocketAddr, String> {
    let Ok(address) = text.parse::<SocketAddr>() else { return Err(format!("{ADDRESS_VAR} is not {EXPECTED}")) };
    let loopback = match address {
        SocketAddr::V4(v4) => v4.ip().is_loopback(),
        SocketAddr::V6(v6) => v6.ip().is_loopback() && v6.flowinfo() == 0,
    };
    if !loopback {
        let mapped = matches!(address.ip(), IpAddr::V6(v6) if v6.to_ipv4_mapped().is_some());
        let hint = if mapped { " (an IPv4-mapped address: write the IPv4 address itself)" } else { "" };
        return Err(format!("{ADDRESS_VAR} is not a loopback address{hint}: {EXPECTED} expected"));
    }
    if address.port() == 0 {
        return Err(format!("{ADDRESS_VAR} has port 0, which is no port to dial: {EXPECTED} expected"));
    }
    // (one spelling an endpoint: `[::1%0]` and a port written `05000` name the same one as `[::1]` and `5000`)
    let plain = match address {
        SocketAddr::V6(v6) => SocketAddr::from((*v6.ip(), v6.port())),
        v4 => v4,
    };
    if plain.to_string() != text {
        return Err(format!("{ADDRESS_VAR} is not written plainly (no scope, no leading zeros): write {plain}"));
    }
    Ok(plain)
}

/// `Context.HostCall`'s call: `request` sent to this process's host, its reply read. `deadline` is the run's wall-clock deadline,
/// when it has one (watchdog.rs): the call ends there, whatever it is doing.
#[doc(hidden)]
pub fn call(request: &[u8], deadline: Option<Instant>) -> Called {
    match HOST.get().and_then(Option::as_ref) {
        Some(link) => link.call(request, deadline),
        None => Called { result: Err(Failure::new(format!("no host ({ADDRESS_VAR} and {TOKEN_VAR} are not set)"))), blocked: Duration::ZERO },
    }
}

/// `bytes` with the unit a person reads them in
fn sized(bytes: u64) -> String {
    if bytes >= 1 << 20 { format!("{bytes} bytes ({:.1} MiB)", bytes as f64 / (1u64 << 20) as f64) } else { format!("{bytes} bytes") }
}

/// The wait ended at the run's wall-clock cap
fn capped() -> Failure {
    Failure { message: "the run reached its wall-clock cap (--max-wall-seconds) while it waited for the host".into(), capped: true }
}

/// The time left before `deadline` (none: it has come)
fn left(deadline: Instant) -> Option<Duration> {
    deadline.checked_duration_since(Instant::now()).filter(|left| !left.is_zero())
}

/// A socket's wait ended at its timeout (Windows says so with `TimedOut`, other systems with `WouldBlock`)
fn timed_out(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock)
}

/// Why a dial gave no connection: it was not tried (the deadline came first), or it was and failed
#[doc(hidden)]
pub enum Dialled {
    NotTried(Failure),
    Failed(Failure),
}

/// How an exchange ended for the session: the connection kept (nothing was sent, or the exchange is whole), or lost
enum Ended {
    Kept(Connection),
    /// No connection was made, and nothing that would end the session happened (the deadline came before the dial)
    Untouched,
    Lost,
}

impl Link {
    #[doc(hidden)]
    pub fn new(address: SocketAddr, token: Vec<u8>) -> Link {
        Link { address, token, session: Mutex::new(Session::default()), turn: Condvar::new() }
    }

    #[doc(hidden)]
    pub fn lock(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    /// One call: its turn (calls on other threads take turns), the connection dialled when there is none (the token first), the
    /// request's frame sent, the reply's frame read; all of it no later than `deadline`, checked again before each wait, read and
    /// write and before the reply is given. What it refused before it sent a byte leaves the connection as it was; a failure of the
    /// connection ends the session ([`Session::lost`]).
    #[doc(hidden)]
    pub fn call(&self, request: &[u8], deadline: Option<Instant>) -> Called {
        let mut blocked = Duration::ZERO;
        let result = self.take_turn(request, deadline, &mut blocked);
        Called { result, blocked }
    }

    fn take_turn(&self, request: &[u8], deadline: Option<Instant>, blocked: &mut Duration) -> Result<Vec<u8>, Failure> {
        if request.len() > MAX_FRAME {
            return Err(Failure::new(format!("the request is {}, over the limit of {}; nothing was sent", sized(request.len() as u64), sized(MAX_FRAME as u64))));
        }
        let mut session = self.lock();
        while session.busy {
            let began = Instant::now();
            session = match deadline {
                None => self.turn.wait(session).unwrap_or_else(|poison| poison.into_inner()),
                Some(deadline) => {
                    let Some(left) = left(deadline) else { return Err(capped()) };
                    self.turn.wait_timeout(session, left).unwrap_or_else(|poison| poison.into_inner()).0
                }
            };
            *blocked += began.elapsed();
        }
        if let Some(lost) = &session.lost {
            return Err(Failure::new(format!("the connection to the host is gone ({lost}); r-engine does not dial again in this run: a new run starts a new session")));
        }
        if deadline.is_some_and(|deadline| left(deadline).is_none()) {
            return Err(capped());
        }
        session.busy = true;
        let connection = session.connection.take();
        drop(session);
        let (ended, result) = self.exchange(connection, request, deadline, blocked);
        let mut session = self.lock();
        session.busy = false;
        match ended {
            Ended::Kept(connection) => session.connection = Some(connection),
            Ended::Untouched => {}
            Ended::Lost => session.lost = Some(result.as_ref().err().map_or_else(|| "lost".into(), |failure| failure.message.clone())),
        }
        drop(session);
        // (every waiter looks again: the next takes its turn, and one that finds the session gone, or its deadline come, leaves)
        self.turn.notify_all();
        // (an exchange that ended past the deadline ends there too: the run stops at its cap)
        match result {
            Ok(_) if deadline.is_some_and(|deadline| left(deadline).is_none()) => Err(capped()),
            result => result,
        }
    }

    fn exchange(&self, connection: Option<Connection>, request: &[u8], deadline: Option<Instant>, blocked: &mut Duration) -> (Ended, Result<Vec<u8>, Failure>) {
        let mut connection = match connection {
            Some(connection) => connection,
            None => match self.dial(deadline, blocked) {
                Ok(connection) => connection,
                Err(Dialled::NotTried(failure)) => return (Ended::Untouched, Err(failure)),
                // (a connection was attempted: whatever answered, or did not, the session is done with it)
                Err(Dialled::Failed(failure)) => return (Ended::Lost, Err(failure)),
            },
        };
        let mut io = Io { connection: &mut connection, deadline, blocked, sent: 0 };
        let result = io.exchange(&self.token, request);
        let sent = io.sent;
        match result {
            Ok(reply) => (Ended::Kept(connection), Ok(reply)),
            // (the deadline came before a byte went out: the connection is as it was)
            Err(failure) if failure.capped && sent == 0 => (Ended::Kept(connection), Err(failure)),
            Err(failure) => (Ended::Lost, Err(failure)),
        }
    }

    /// A new connection to the host, no later than `deadline`. A deadline that came before it is [`Dialled::NotTried`]; a failed
    /// attempt, the deadline's included, is [`Dialled::Failed`] (the cap's message when the deadline ended it)
    fn dial(&self, deadline: Option<Instant>, blocked: &mut Duration) -> Result<Connection, Dialled> {
        let wait = match deadline {
            Some(deadline) => left(deadline).ok_or_else(|| Dialled::NotTried(capped()))?.min(CONNECT_TIMEOUT),
            None => CONNECT_TIMEOUT,
        };
        let began = Instant::now();
        let stream = TcpStream::connect_timeout(&self.address, wait);
        *blocked += began.elapsed();
        let stream = stream.map_err(|error| {
            if deadline.is_some_and(|deadline| left(deadline).is_none()) {
                return Dialled::Failed(capped());
            }
            Dialled::Failed(Failure::new(format!("cannot connect to the host at {} ({ADDRESS_VAR}): {error}", self.address)))
        })?;
        self.connected(stream)
    }

    /// The dial's connection, unless it reached r-engine itself: when nothing listens on the port, the system can give the dial that
    /// same port as its own, and TCP joins the two ends (a simultaneous open). r-engine would send itself the token and read it back
    /// as the reply; it is refused as a refused dial is, before anything is sent
    #[doc(hidden)]
    pub fn connected(&self, stream: TcpStream) -> Result<Connection, Dialled> {
        if let (Ok(local), Ok(peer)) = (stream.local_addr(), stream.peer_addr())
            && local == peer
        {
            return Err(Dialled::Failed(Failure::new(format!("cannot connect to the host at {} ({ADDRESS_VAR}): nothing listens there (the dial reached r-engine itself)", self.address))));
        }
        // (a request and its reply are one exchange each: nothing to gain from waiting to fill a segment)
        let _ = stream.set_nodelay(true);
        Ok(Connection { stream, greeted: false, timed: false })
    }
}

/// One exchange's reads and writes on a connection: each no later than the deadline (the time left set as its timeout just
/// before it; one that timed out within [`TIMER_SLACK`] of the deadline ends at it, with the cap), the time blocked in them
/// counted, the bytes sent counted
#[doc(hidden)]
pub struct Io<'a> {
    #[doc(hidden)]
    pub connection: &'a mut Connection,
    #[doc(hidden)]
    pub deadline: Option<Instant>,
    #[doc(hidden)]
    pub blocked: &'a mut Duration,
    #[doc(hidden)]
    pub sent: usize,
}

impl Io<'_> {
    fn exchange(&mut self, token: &[u8], request: &[u8]) -> Result<Vec<u8>, Failure> {
        // (what goes before the request's bytes: the token's frame on a new connection, then the request's length; a short
        // request goes in the same write; a long one on a greeted connection goes after its length, which is on the stack)
        let length = (request.len() as u32).to_le_bytes();
        self.clear_timeouts()?;
        if self.connection.greeted && request.len() > ONE_WRITE {
            self.write_all(&length)?;
            self.write_all(request)?;
        } else {
            let short = request.len() <= ONE_WRITE;
            let mut head = Vec::with_capacity(if self.connection.greeted { 0 } else { 4 + token.len() } + 4 + if short { request.len() } else { 0 });
            if !self.connection.greeted {
                head.extend_from_slice(&(token.len() as u32).to_le_bytes());
                head.extend_from_slice(token);
            }
            head.extend_from_slice(&length);
            if short {
                head.extend_from_slice(request);
            }
            self.write_all(&head)?;
            self.connection.greeted = true;
            if !short {
                self.write_all(request)?;
            }
        }
        let mut length = [0u8; 4];
        let mut got = 0;
        while got < length.len() {
            match self.read(&mut length[got..])? {
                0 if got == 0 => return Err(Failure::new("the host closed the connection before it replied".into())),
                0 => return Err(Failure::new(format!("the host closed the connection after {got} of the 4 bytes of the reply's length"))),
                read => got += read,
            }
        }
        let length = u32::from_le_bytes(length) as usize;
        if length > MAX_FRAME {
            return Err(Failure::new(format!("the host's reply is {}, over the limit of {}; none of it was read", sized(length as u64), sized(MAX_FRAME as u64))));
        }
        // (as it comes: a host that says more than it sends costs only what it sent)
        let mut reply = Vec::with_capacity(length.min(FIRST_RESERVE));
        let mut chunk = [0u8; 16 << 10];
        while reply.len() < length {
            let want = (length - reply.len()).min(chunk.len());
            match self.read(&mut chunk[..want])? {
                0 => return Err(Failure::new(format!("the host closed the connection after {} of the reply's {}", reply.len(), sized(length as u64)))),
                read => reply.extend_from_slice(&chunk[..read]),
            }
        }
        Ok(reply)
    }

    /// With no deadline, a timeout an earlier call set is cleared (once); with one, each read and write sets its own
    fn clear_timeouts(&mut self) -> Result<(), Failure> {
        if self.deadline.is_none() && self.connection.timed {
            let stream = &self.connection.stream;
            stream.set_read_timeout(None).and_then(|()| stream.set_write_timeout(None)).map_err(|error| self.failure(error, "set its timeouts"))?;
            self.connection.timed = false;
        }
        Ok(())
    }

    /// The time left as the next read's or write's timeout (none without a deadline), or the cap's failure once it has come
    fn arm(&mut self, read: bool) -> Result<(), Failure> {
        let Some(deadline) = self.deadline else { return Ok(()) };
        let left = left(deadline).ok_or_else(capped)?;
        let stream = &self.connection.stream;
        let set = if read { stream.set_read_timeout(Some(left)) } else { stream.set_write_timeout(Some(left)) };
        set.map_err(|error| self.failure(error, "set its timeouts"))?;
        self.connection.timed = true;
        Ok(())
    }

    #[doc(hidden)]
    pub fn write_all(&mut self, mut bytes: &[u8]) -> Result<(), Failure> {
        while !bytes.is_empty() {
            self.arm(false)?;
            let began = Instant::now();
            let written = self.connection.stream.write(bytes);
            *self.blocked += began.elapsed();
            match written {
                Ok(0) => return Err(Failure::new("the connection to the host broke while r-engine sent the request: it took no more bytes".into())),
                Ok(count) => {
                    self.sent += count;
                    bytes = &bytes[count..];
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                // (a write is never made again after a timeout, which leaves what it sent unknown: one that timed out further
                // from the deadline than the timer's slack is a broken connection)
                Err(error) if timed_out(&error) && self.near_deadline() => return Err(self.at_the_cap()),
                Err(error) => return Err(self.failure(error, "sent the request")),
            }
        }
        Ok(())
    }

    #[doc(hidden)]
    pub fn read(&mut self, buffer: &mut [u8]) -> Result<usize, Failure> {
        loop {
            self.arm(true)?;
            let began = Instant::now();
            let read = self.connection.stream.read(buffer);
            *self.blocked += began.elapsed();
            match read {
                Ok(count) => return Ok(count),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) if matches!(error.kind(), ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted) && !self.past_deadline() => {
                    return Err(Failure::new(format!("the host closed the connection ({error})")));
                }
                // (the time left was the read's timeout, and the platform's timer can end that wait before the run's clock
                // reaches the deadline: within its slack the deadline has come; a wait that ended earlier waits again for the
                // time still left)
                Err(error) if timed_out(&error) && self.deadline.is_some() => {
                    if self.near_deadline() {
                        return Err(self.at_the_cap());
                    }
                }
                Err(error) => return Err(self.failure(error, "read the reply")),
            }
        }
    }

    fn past_deadline(&self) -> bool {
        self.deadline.is_some_and(|deadline| left(deadline).is_none())
    }

    /// The deadline has come, or is no further than [`TIMER_SLACK`] away
    fn near_deadline(&self) -> bool {
        self.deadline.is_some_and(|deadline| left(deadline).is_none_or(|left| left <= TIMER_SLACK))
    }

    /// The cap's failure, once the run's clock has reached the deadline: what is left of it is slept out (time blocked, as the
    /// socket's wait was), so the call ends no earlier than the deadline and the run stops at its cap
    fn at_the_cap(&mut self) -> Failure {
        if let Some(deadline) = self.deadline {
            let began = Instant::now();
            while let Some(left) = left(deadline) {
                std::thread::sleep(left);
            }
            *self.blocked += began.elapsed();
        }
        capped()
    }

    /// A socket error, as the deadline says it is: the cap's once it has come (a write's timeout further before it than
    /// [`TIMER_SLACK`] is a broken connection)
    fn failure(&self, error: std::io::Error, while_it: &str) -> Failure {
        if self.past_deadline() {
            return capped();
        }
        Failure::new(format!("the connection to the host broke while r-engine {while_it}: {error}"))
    }
}
