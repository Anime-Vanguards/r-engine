#[allow(unused_imports)]
use r_engine::world::physics::skateboard::BoardInEngine as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;
use std::{
    net::TcpListener,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread::JoinHandle,
};

/// A test host on an ephemeral port of 127.0.0.1: `serve` gets each connection it accepts on a thread of its own; dropping it
/// stops the accepting and joins every thread (a connection's reads and writes give up after 30 s, so none can hold the join)
struct TestHost {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    accepting: Option<JoinHandle<()>>,
    serving: Arc<Mutex<Vec<JoinHandle<()>>>>,
    connections: Arc<AtomicUsize>,
}

impl TestHost {
    fn start(serve: impl Fn(TcpStream) + Send + Sync + 'static) -> TestHost {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        // (the accepting thread looks for connections every millisecond rather than blocking in accept: a stop needs no
        // connection of its own to wake it, which a machine out of ephemeral ports cannot make)
        listener.set_nonblocking(true).unwrap();
        let (stop, serving, connections) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicUsize::new(0)));
        let serve = Arc::new(serve);
        let (stopped, threads, counted) = (stop.clone(), serving.clone(), connections.clone());
        let accepting = std::thread::spawn(move || {
            loop {
                // (read before the look: a stop seen here comes after every connection made before it, so the look finds them)
                let stopping = stopped.load(Ordering::SeqCst);
                let stream = match listener.accept() {
                    Ok((stream, _)) => stream,
                    Err(error) if error.kind() == ErrorKind::WouldBlock && !stopping => {
                        std::thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                    Err(_) => return,
                };
                counted.fetch_add(1, Ordering::SeqCst);
                // (one the thread takes only after the stop is counted, not served: a busy machine can hold the thread back
                // past a whole call)
                if stopping {
                    continue;
                }
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
                stream.set_write_timeout(Some(Duration::from_secs(30))).unwrap();
                let serve = serve.clone();
                threads.lock().unwrap().push(std::thread::spawn(move || serve(stream)));
            }
        });
        TestHost { address, stop, accepting: Some(accepting), serving, connections }
    }

    /// How many connections were made to it, counted once it has stopped: each one made before this call, however late the
    /// accepting thread took it
    fn connections(mut self) -> usize {
        self.stop();
        self.connections.load(Ordering::SeqCst)
    }

    fn stop(&mut self) {
        let Some(accepting) = self.accepting.take() else { return };
        self.stop.store(true, Ordering::SeqCst);
        let _ = accepting.join();
        for thread in std::mem::take(&mut *self.serving.lock().unwrap()) {
            let _ = thread.join();
        }
    }
}

impl Drop for TestHost {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A frame of at most `limit` bytes, the length read as the wire has it (4 bytes, little-endian) and checked before anything is
/// allocated for it
fn read_frame(stream: &mut TcpStream, limit: usize) -> Option<Vec<u8>> {
    let mut length = [0u8; 4];
    stream.read_exact(&mut length).ok()?;
    let length = u32::from_le_bytes(length) as usize;
    if length > limit {
        return None;
    }
    let mut bytes = vec![0u8; length];
    stream.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn write_frame(stream: &mut TcpStream, bytes: &[u8]) {
    let _ = stream.write_all(&(bytes.len() as u32).to_le_bytes());
    let _ = stream.write_all(bytes);
}

/// A host that checks the token, then answers each request with its bytes reversed
fn echo(token: &'static [u8]) -> impl Fn(TcpStream) + Send + Sync + 'static {
    move |mut stream| {
        if read_frame(&mut stream, token.len()).as_deref() != Some(token) {
            return;
        }
        while let Some(mut request) = read_frame(&mut stream, MAX_FRAME) {
            request.reverse();
            write_frame(&mut stream, &request);
        }
    }
}

/// A host that takes the token and a request, then sends `answer` as it is and holds the connection until r-engine closes it
fn answering(answer: &'static [u8]) -> impl Fn(TcpStream) + Send + Sync + 'static {
    move |mut stream| {
        let _ = read_frame(&mut stream, 64);
        let _ = read_frame(&mut stream, 1 << 20);
        let _ = stream.write_all(answer);
        let _ = stream.read(&mut [0u8; 1]);
    }
}

fn link(host: &TestHost) -> Link {
    Link::new(host.address, b"tok".to_vec())
}

/// A port of 127.0.0.1 that refuses dials, held until this is dropped. Windows retries a refused loopback dial for ~2 s, and a
/// port merely freed was given to the host of a test running beside the one dialling it in that time: the dial reached that
/// host and both tests failed (4 of 1,600 stressed runs, 2026-12-03). There a connected socket keeps the port (bound, not
/// listening), so no other socket of the process is given it; its fields drop in order, the accepted end first, so the port
/// keeps no TIME_WAIT. Elsewhere a refused dial fails at once, and the port is freed (a closing socket that holds it there
/// would refuse the test's own listener the port afterwards).
struct Refusing {
    address: SocketAddr,
    _hold: Option<(TcpStream, TcpStream, TcpListener)>,
}

fn refusing() -> Refusing {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    if !cfg!(windows) {
        return Refusing { address: listener.local_addr().unwrap(), _hold: None };
    }
    let dialled = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (accepted, _) = listener.accept().unwrap();
    Refusing { address: dialled.local_addr().unwrap(), _hold: Some((accepted, dialled, listener)) }
}

#[test]
fn only_a_numeric_loopback_address_with_a_port_written_plainly_is_taken() {
    for good in ["127.0.0.1:5000", "127.1.2.3:1", "[::1]:65535"] {
        assert_eq!(parse_address(good).map(|address| address.to_string()).as_deref(), Ok(good));
    }
    for (bad, says) in [
        ("localhost:5000", "is not a numeric loopback address"),
        ("example.com:80", "is not a numeric loopback address"),
        ("127.0.0.1", "is not a numeric loopback address"),
        ("127.0.0.1:", "is not a numeric loopback address"),
        (" 127.0.0.1:5000", "is not a numeric loopback address"),
        ("127.000.000.001:5000", "is not a numeric loopback address"),
        ("0.0.0.0:5000", "is not a loopback address"),
        ("10.0.0.1:5000", "is not a loopback address"),
        ("[::]:5000", "is not a loopback address"),
        ("[::ffff:127.0.0.1]:5000", "an IPv4-mapped address: write the IPv4 address itself"),
        ("127.0.0.1:0", "has port 0"),
        ("127.0.0.1:05000", "is not written plainly (no scope, no leading zeros): write 127.0.0.1:5000"),
        ("[::1%0]:5000", "write [::1]:5000"),
    ] {
        let error = parse_address(bad).unwrap_err();
        assert!(error.starts_with("R_ENGINE_HOST_CALL ") && error.contains(says), "{bad}: {error}");
    }
    // (a scope other than 0: refused, however the parser reads it)
    assert!(parse_address("[::1%3]:5000").is_err());
    // (the value is never quoted: a token set in the address by mistake is not printed)
    for value in ["s3cr3t-token-value", "127.0.0.1:s3cr3t-token-value", "s3cr3t-token-value:5000"] {
        let error = parse_address(value).unwrap_err();
        assert!(!error.contains("s3cr3t"), "{error}");
    }
}

#[test]
fn both_variables_or_neither() {
    let os = |text: &str| Some(OsString::from(text));
    assert_eq!(setting(None, None), Ok(None));
    assert_eq!(setting(os(""), os("")), Ok(None), "an empty variable is unset");
    assert!(setting(os("127.0.0.1:5000"), None).unwrap_err().contains("R_ENGINE_HOST_CALL is set without R_ENGINE_HOST_TOKEN"));
    assert!(setting(None, os("secret")).unwrap_err().contains("R_ENGINE_HOST_TOKEN is set without R_ENGINE_HOST_CALL"));
    let (address, token) = setting(os("127.0.0.1:5000"), os("secret")).unwrap().unwrap();
    assert_eq!((address.to_string().as_str(), token.as_slice()), ("127.0.0.1:5000", &b"secret"[..]));
    let error = setting(os("secret-value"), os("secret-value")).unwrap_err();
    assert!(!error.contains("secret-value"), "{error}");
}

/// The bytes on the wire, read and written by a host that uses no codec of this module's: the token's frame first (its length
/// 4 bytes, little-endian), then each request's frame, and each reply's frame back; lengths over 255 show the byte order
#[test]
fn the_wire_is_little_endian_lengths_the_token_first_and_one_frame_each_way() {
    let host = TestHost::start(|mut stream| {
        let expect = |stream: &mut TcpStream, bytes: &[u8]| {
            let mut got = vec![0u8; bytes.len()];
            stream.read_exact(&mut got).unwrap();
            assert_eq!(got, bytes);
        };
        expect(&mut stream, &[3, 0, 0, 0, b't', b'o', b'k']);
        expect(&mut stream, &[5, 0, 0, 0, b'h', b'e', b'l', b'l', b'o']);
        stream.write_all(&[2, 0, 0, 0, b'o', b'k']).unwrap();
        // (a request of 260 bytes: 0x104; a reply of 258)
        expect(&mut stream, &[[4, 1, 0, 0].as_slice(), &[b'x'; 260]].concat());
        stream.write_all(&[[2, 1, 0, 0].as_slice(), &[b'y'; 258]].concat()).unwrap();
        // (a request of 5,000 bytes, past one write: 0x1388)
        expect(&mut stream, &[[0x88, 0x13, 0, 0].as_slice(), &[b'z'; 5000]].concat());
        stream.write_all(&[0, 0, 0, 0]).unwrap();
        let _ = stream.read(&mut [0u8; 1]);
    });
    let link = link(&host);
    assert_eq!(link.call(b"hello", None).result.unwrap(), b"ok");
    assert_eq!(link.call(&[b'x'; 260], None).result.unwrap(), [b'y'; 258]);
    assert_eq!(link.call(&[b'z'; 5000], None).result.unwrap(), b"");
    drop(link);
    assert_eq!(host.connections(), 1);
}

/// The token comes first, once a connection; each request is a frame and its reply's bytes come back, binary ones too
#[test]
fn a_call_sends_the_token_once_then_one_frame_and_reads_one_back() {
    let host = TestHost::start(echo(b"tok"));
    let link = link(&host);
    assert_eq!(link.call(b"hello", None).result.unwrap(), b"olleh");
    assert_eq!(link.call(b"", None).result.unwrap(), b"");
    assert_eq!(link.call(&[0, 255, 10, 0], None).result.unwrap(), [0, 10, 255, 0]);
    let big = vec![7u8; 3 << 20];
    assert_eq!(link.call(&big, None).result.unwrap(), big);
    // (the host closes a connection whose first frame is not its token: the call raises)
    let stranger = Link::new(host.address, b"not-it".to_vec());
    assert!(stranger.call(b"x", None).result.unwrap_err().message.starts_with("the host closed the connection"));
    drop((link, stranger));
    assert_eq!(host.connections(), 2);
}

/// A refused dial ends the session: a later call raises that it is gone and dials nothing, even with a listener on the port
/// now (nothing proves it is the host)
#[test]
fn a_refused_connection_raises_and_nothing_dials_again() {
    let refusing = refusing();
    let address = refusing.address;
    let link = Link::new(address, b"tok".to_vec());
    let failure = link.call(b"x", None).result.unwrap_err();
    assert!(failure.message.starts_with(&format!("cannot connect to the host at {address} (R_ENGINE_HOST_CALL): ")), "{}", failure.message);
    assert!(!failure.capped);
    drop(refusing);
    let listener = TcpListener::bind(address).unwrap();
    listener.set_nonblocking(true).unwrap();
    let again = link.call(b"x", None).result.unwrap_err();
    assert!(again.message.starts_with("the connection to the host is gone (cannot connect to the host at "), "{}", again.message);
    assert!(again.message.ends_with("r-engine does not dial again in this run: a new run starts a new session"), "{}", again.message);
    assert_eq!(listener.accept().map(|_| ()).unwrap_err().kind(), ErrorKind::WouldBlock, "no second dial");
}

/// A dial the deadline ended (Windows retries a refused loopback connection for about 2 s, so a 300 ms deadline ends it; a
/// system that refuses at once fails it before the deadline) ends the session as any failed dial does: the next call raises
/// that it is gone and dials nothing, though the port has a listener now. Only a deadline that came before the dial leaves the
/// session as it was ([`a_silent_host_holds_the_call_until_the_runs_deadline`]).
#[test]
fn a_dial_that_failed_at_its_deadline_ends_the_session() {
    let refusing = refusing();
    let address = refusing.address;
    let link = Link::new(address, b"tok".to_vec());
    // (a machine that holds this thread up for 300 ms has the deadline come before the dial, which leaves the session: again)
    for _ in 0..20 {
        let first = link.call(b"x", Some(Instant::now() + Duration::from_millis(300))).result.unwrap_err();
        assert!(first.capped || first.message.starts_with("cannot connect"), "{}", first.message);
        if link.lock().lost.is_some() {
            break;
        }
    }
    drop(refusing);
    let listener = TcpListener::bind(address).unwrap();
    listener.set_nonblocking(true).unwrap();
    let again = link.call(b"y", Some(Instant::now() + Duration::from_secs(5)));
    assert_eq!(again.blocked, Duration::ZERO, "at once: it waited for nothing");
    let again = again.result.unwrap_err();
    assert!(again.message.starts_with("the connection to the host is gone ("), "{}", again.message);
    assert_eq!(listener.accept().map(|_| ()).unwrap_err().kind(), ErrorKind::WouldBlock, "no second dial");
}

/// A dial that reached r-engine itself is no host: when nothing listens on the port, the system can give the dial that same port as
/// its own and TCP joins the two ends, so r-engine would read its own token back as the reply. It is refused as a refused dial is,
/// before anything is sent. Made here on purpose, with a socket bound to the port it then dials (std has no call for that)
#[cfg(windows)]
#[test]
fn a_dial_that_reached_r_engine_itself_is_refused() {
    use std::os::windows::io::FromRawSocket;
    /// Winsock's `sockaddr_in`
    #[allow(dead_code)]
    #[repr(C)]
    struct SockaddrIn {
        family: u16,
        port: u16,
        address: [u8; 4],
        zero: [u8; 8],
    }
    #[link(name = "ws2_32")]
    unsafe extern "system" {
        fn WSASocketW(family: i32, kind: i32, protocol: i32, info: *const std::ffi::c_void, group: u32, flags: u32) -> usize;
        fn bind(socket: usize, address: *const SockaddrIn, length: i32) -> i32;
        fn connect(socket: usize, address: *const SockaddrIn, length: i32) -> i32;
    }
    // (std starts Winsock with its first socket: the host's)
    let host = TestHost::start(echo(b"tok"));
    let at = |port: u16| SockaddrIn { family: 2, port: port.to_be(), address: [127, 0, 0, 1], zero: [0; 8] };
    let length = size_of::<SockaddrIn>() as i32;
    // (AF_INET, SOCK_STREAM, IPPROTO_TCP; WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT, as std makes its sockets)
    // SAFETY: plain Winsock calls on a socket this test owns, with a sockaddr_in that outlives each call
    let raw = unsafe { WSASocketW(2, 1, 6, std::ptr::null(), 0, 0x01 | 0x80) };
    assert_ne!(raw, usize::MAX, "a socket");
    // SAFETY: the socket was just made, and nothing else owns it (closed when this drops)
    let itself = unsafe { TcpStream::from_raw_socket(raw as u64) };
    assert_eq!(unsafe { bind(raw, &at(0), length) }, 0, "bound to a port the system picks");
    let port = itself.local_addr().unwrap().port();
    assert_eq!(unsafe { connect(raw, &at(port), length) }, 0, "dialled its own port");
    assert_eq!(itself.peer_addr().unwrap(), itself.local_addr().unwrap(), "joined to itself");
    let link = Link::new(itself.peer_addr().unwrap(), b"tok".to_vec());
    let Err(Dialled::Failed(failure)) = link.connected(itself) else { panic!("a connection to r-engine itself was taken for the host") };
    assert_eq!(failure, Failure::new(format!("cannot connect to the host at 127.0.0.1:{port} (R_ENGINE_HOST_CALL): nothing listens there (the dial reached r-engine itself)")));
    assert!(self::link(&host).connected(TcpStream::connect(host.address).unwrap()).is_ok(), "a connection to the host is taken");
}

/// A host that closes the connection before its reply, in the middle of its length or of its bytes: each raises, named, and
/// ends the session (a later call is refused without a dial)
#[test]
fn a_connection_closed_before_or_in_a_reply_raises_and_ends_the_session() {
    for (answer, says) in [
        (&b""[..], "the host closed the connection before it replied"),
        (&[0, 0][..], "the host closed the connection after 2 of the 4 bytes of the reply's length"),
        (&[10, 0, 0, 0, 1, 2, 3][..], "the host closed the connection after 3 of the reply's 10 bytes"),
    ] {
        let host = TestHost::start(move |mut stream| {
            let _ = read_frame(&mut stream, 64);
            let _ = read_frame(&mut stream, 64);
            let _ = stream.write_all(answer);
        });
        let link = link(&host);
        assert_eq!(link.call(b"req", None).result.unwrap_err().message, says);
        let gone = link.call(b"req", None).result.unwrap_err().message;
        assert_eq!(gone, format!("the connection to the host is gone ({says}); r-engine does not dial again in this run: a new run starts a new session"));
        drop(link);
        assert_eq!(host.connections(), 1);
    }
}

/// A reply whose length is over the limit raises at once, before any of it is read (the host sends its length alone and holds
/// the connection open: a call that waited for the bytes would never return), and ends the session
#[test]
fn a_reply_over_the_limit_raises_before_it_is_read() {
    let host = TestHost::start(answering(&[1, 0, 0, 4]));
    let link = link(&host);
    let failure = link.call(b"req", None).result.unwrap_err();
    assert_eq!(failure.message, "the host's reply is 67108865 bytes (64.0 MiB), over the limit of 67108864 bytes (64.0 MiB); none of it was read");
    let session = link.lock();
    assert!(session.connection.is_none() && session.lost.is_some());
    drop(session);
    drop(link);
    let host = TestHost::start(echo(b"tok"));
    let at_limit = vec![1u8; MAX_FRAME];
    let link = self::link(&host);
    assert_eq!(link.call(&at_limit, None).result.unwrap().len(), MAX_FRAME, "a frame of the limit goes both ways");
}

/// A request over the limit raises before anything is sent: no connection is made for it, and one made already stays
#[test]
fn a_request_over_the_limit_raises_and_sends_nothing() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let link = Link::new(listener.local_addr().unwrap(), b"tok".to_vec());
    let failure = link.call(&vec![0u8; MAX_FRAME + 1], None).result.unwrap_err();
    assert_eq!(failure.message, "the request is 67108865 bytes (64.0 MiB), over the limit of 67108864 bytes (64.0 MiB); nothing was sent");
    assert_eq!(listener.accept().map(|_| ()).unwrap_err().kind(), ErrorKind::WouldBlock, "no connection");
    let host = TestHost::start(echo(b"tok"));
    let link = self::link(&host);
    assert_eq!(link.call(b"ab", None).result.unwrap(), b"ba");
    assert!(link.call(&vec![0u8; MAX_FRAME + 1], None).result.is_err());
    assert_eq!(link.call(b"cd", None).result.unwrap(), b"dc", "the connection is as it was");
    drop(link);
    assert_eq!(host.connections(), 1);
}

/// A host that takes the request and never answers: the call waits until the run's deadline, then raises as the cap's and
/// ends the session. The call returns no earlier than the deadline on the run's own clock. A try in which the host never read
/// the request (a busy machine held r-engine's thread or the host's past the deadline: r-engine sends nothing once it has come) cut no
/// exchange, and another is made with a deadline four times as far, up to three
#[test]
fn a_silent_host_holds_the_call_until_the_runs_deadline() {
    let (mut cut, mut wait) = (false, Duration::from_millis(300));
    for _ in 0..3 {
        // (a host that takes the token and the request, notes that it read the request, and holds the connection until r-engine
        // closes it)
        let had = Arc::new(AtomicBool::new(false));
        let host = TestHost::start({
            let had = had.clone();
            move |mut stream| {
                let _ = read_frame(&mut stream, 64);
                if read_frame(&mut stream, 64).is_some() {
                    had.store(true, Ordering::SeqCst);
                }
                let _ = stream.read(&mut [0u8; 1]);
            }
        });
        let link = link(&host);
        let started = Instant::now();
        let deadline = started + wait;
        let failure = link.call(b"req", Some(deadline)).result.unwrap_err();
        let ended = Instant::now();
        assert!(failure.capped, "{}", failure.message);
        assert!(ended >= deadline && ended < deadline + Duration::from_secs(10), "{:?} for a deadline of {wait:?}", ended - started);
        let lost = link.lock().lost.is_some();
        // (a deadline gone already: no dial)
        let fresh = self::link(&host);
        assert!(fresh.call(b"req", Some(Instant::now() - Duration::from_millis(1))).result.unwrap_err().capped);
        let session = fresh.lock();
        assert!(session.connection.is_none() && session.lost.is_none(), "nothing happened to the session");
        drop(session);
        drop((link, fresh));
        assert_eq!(host.connections(), 1);
        // (the host read the request: r-engine sent it before the deadline, which cut the exchange)
        if had.load(Ordering::SeqCst) {
            assert!(lost, "the exchange was cut: the session ends");
            cut = true;
            break;
        }
        wait *= 4;
    }
    assert!(cut, "in none of 3 tries, the last with a deadline of {:?}, did the host read the request", wait / 4);
}

/// A wait that ended before the deadline, however it ended (a socket the system answers at once stands in for a timer that
/// ends the wait early): a read further from the deadline than the timer's slack waits again for the time left, and one
/// within it ends at the deadline with the cap, never before it and never as a broken connection. A write is never made
/// again: within the slack it ends at the deadline with the cap, and further from it the connection is broken
#[test]
fn a_wait_that_ended_before_the_deadline_ends_at_it() {
    fn ended(connection: &mut Connection, wait: Duration, write: bool) -> (Failure, bool) {
        let (mut blocked, deadline) = (Duration::ZERO, Instant::now() + wait);
        let mut io = Io { connection, deadline: Some(deadline), blocked: &mut blocked, sent: 0 };
        let failure = if write {
            // (until the connection takes no more: the host reads nothing)
            let chunk = vec![0u8; 64 << 10];
            (0..4096).find_map(|_| io.write_all(&chunk).err()).expect("a write that waits")
        } else {
            io.read(&mut [0u8; 4]).unwrap_err()
        };
        (failure, Instant::now() >= deadline)
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (_host, _) = listener.accept().unwrap();
    stream.set_nonblocking(true).unwrap();
    let mut connection = Connection { stream, greeted: true, timed: false };
    for wait in [Duration::from_millis(30), Duration::from_millis(5)] {
        let (failure, at_deadline) = ended(&mut connection, wait, false);
        assert!(failure.capped && at_deadline, "a read {wait:?} from the deadline: {} (at it: {at_deadline})", failure.message);
    }
    let (failure, at_deadline) = ended(&mut connection, Duration::from_millis(5), true);
    assert!(failure.capped && at_deadline, "a write 5 ms from the deadline: {} (at it: {at_deadline})", failure.message);
    let (failure, at_deadline) = ended(&mut connection, Duration::from_secs(60), true);
    assert!(!failure.capped && !at_deadline && failure.message.starts_with("the connection to the host broke while r-engine sent the request: "), "{}", failure.message);
}

/// A host that never answers and a short deadline, many times over, each read on a fresh connection that has just sent its
/// request (where Windows ends a wait armed with the time left a few reads in a hundred before the deadline, by up to half a
/// millisecond): every read ends with the cap, no earlier than the deadline, and never as a broken connection. Sixteen
/// threads at once, ten reads each, at deadlines a whole number of milliseconds away (no fraction for the timeout to round
/// up). The host's end closes with the request unread, so the connection is reset and neither end is held in TIME_WAIT (many
/// copies of the test at once would run the machine out of ports)
#[test]
fn a_silent_host_on_fresh_connections_ends_each_read_at_the_cap() {
    let threads: Vec<_> = (0..16u64)
        .map(|thread| {
            std::thread::spawn(move || {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let mut wrong = Vec::new();
                for read in 0..10 {
                    // (many copies of the tests at once can leave the system without the buffers for a dial for a moment,
                    // os error 10055: it is made again)
                    let dial = || TcpStream::connect(listener.local_addr().unwrap()).inspect_err(|_| std::thread::sleep(Duration::from_millis(20)));
                    let mut stream = (0..50).find_map(|_| dial().ok()).expect("a dial in 50 tries");
                    let (host, _) = listener.accept().unwrap();
                    stream.write_all(&[3, 0, 0, 0, b'r', b'e', b'q']).unwrap();
                    let mut connection = Connection { stream, greeted: true, timed: false };
                    let wait = Duration::from_millis(20 + (thread * 10 + read) % 11);
                    let (mut blocked, deadline) = (Duration::ZERO, Instant::now() + wait);
                    let mut io = Io { connection: &mut connection, deadline: Some(deadline), blocked: &mut blocked, sent: 0 };
                    let failure = io.read(&mut [0u8; 4]).unwrap_err();
                    let ended = Instant::now();
                    if !failure.capped || ended < deadline {
                        wrong.push(format!("{:?} before a deadline {wait:?} away: {}", deadline.saturating_duration_since(ended), failure.message));
                    }
                    drop((host, connection));
                }
                wrong
            })
        })
        .collect();
    let wrong: Vec<String> = threads.into_iter().flat_map(|thread| thread.join().unwrap()).collect();
    assert!(wrong.is_empty(), "{} of 160 reads ended otherwise: {wrong:#?}", wrong.len());
}

/// A host that trickles its reply, a byte every 50 ms, makes progress all the time: the call still ends at its deadline (each
/// read waits only for the time left, not a fresh timeout)
#[test]
fn a_trickling_reply_ends_at_the_deadline() {
    // (two minutes of bytes: a call that reads on past its deadline takes them all, which the host notes, and one that ends there
    // closes the connection long before)
    let read_on = Arc::new(AtomicBool::new(false));
    let host = TestHost::start({
        let read_on = read_on.clone();
        move |mut stream| {
            let _ = read_frame(&mut stream, 64);
            let _ = read_frame(&mut stream, 64);
            let _ = stream.write_all(&2400u32.to_le_bytes());
            for _ in 0..2400 {
                if stream.write_all(b".").is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            read_on.store(true, Ordering::SeqCst);
        }
    });
    let link = link(&host);
    let failure = link.call(b"req", Some(Instant::now() + Duration::from_millis(400))).result.unwrap_err();
    assert!(failure.capped, "{}", failure.message);
    assert!(!read_on.load(Ordering::SeqCst), "it read on past its deadline, to the reply's end");
}

/// Calls waiting for their turn behind a call whose connection fails all hear that the session is gone, at once
#[test]
fn every_call_waiting_behind_a_lost_session_hears_it() {
    let host = TestHost::start(|mut stream| {
        let _ = read_frame(&mut stream, 64);
        let _ = read_frame(&mut stream, 64);
        std::thread::sleep(Duration::from_millis(400));
    });
    let link = Arc::new(link(&host));
    let (sender, receiver) = std::sync::mpsc::channel();
    let first = {
        let (link, sender) = (link.clone(), sender.clone());
        std::thread::spawn(move || sender.send(link.call(b"first", None).result.map_err(|failure| failure.message)).unwrap())
    };
    std::thread::sleep(Duration::from_millis(100));
    let waiting: Vec<_> = (0..3)
        .map(|_| {
            let (link, sender) = (link.clone(), sender.clone());
            std::thread::spawn(move || sender.send(link.call(b"later", None).result.map_err(|failure| failure.message)).unwrap())
        })
        .collect();
    let mut gone = 0;
    for _ in 0..4 {
        let result = receiver.recv_timeout(Duration::from_secs(10)).expect("every call returns");
        gone += usize::from(result.unwrap_err().starts_with("the connection to the host is gone"));
    }
    assert_eq!(gone, 3);
    first.join().unwrap();
    for thread in waiting {
        thread.join().unwrap();
    }
}

/// A call that waits for its turn behind a slow call on another thread ends at its own deadline, having sent nothing: the
/// connection stays, and the slow call gets its reply. The waiting call starts once the host has the slow call's request,
/// and the host holds that reply until the waiting call has ended (a fixed 200 ms head start let a loaded machine start the
/// slow call after it: 15 of 960 stressed runs, 2026-12-03).
#[test]
fn a_call_waiting_for_its_turn_ends_at_its_own_deadline() {
    let (holding, held) = std::sync::mpsc::channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    let released = Mutex::new(released);
    let (telling, told) = std::sync::mpsc::channel();
    let host = TestHost::start(move |mut stream| {
        let _ = read_frame(&mut stream, 64);
        while let Some(request) = read_frame(&mut stream, 64) {
            if request == b"slow" {
                holding.send(()).unwrap();
                // (bounded: a call that waited past its deadline for this reply shows as one the host had to answer, not as a hang)
                telling.send(released.lock().unwrap().recv_timeout(Duration::from_secs(120)).is_ok()).unwrap();
            }
            write_frame(&mut stream, &request);
        }
    });
    let link = Arc::new(link(&host));
    assert_eq!(link.call(b"first", None).result.unwrap(), b"first");
    let slow = {
        let link = link.clone();
        std::thread::spawn(move || link.call(b"slow", None).result)
    };
    held.recv_timeout(Duration::from_secs(30)).expect("the host has the slow call's request");
    // (a PC that holds this thread up between the deadline's reading and the wait takes that time off the wait: once more, with a
    // deadline four times as far)
    let mut wait = Duration::from_millis(300);
    loop {
        let called = link.call(b"quick", Some(Instant::now() + wait));
        assert!(called.result.unwrap_err().capped);
        if called.blocked >= wait * 5 / 6 {
            break;
        }
        assert!(wait < Duration::from_secs(10), "the wait for its turn is blocked time: {:?} of {wait:?}", called.blocked);
        wait *= 4;
    }
    release.send(()).unwrap();
    assert!(told.recv().unwrap(), "each call ended while the host still held the slow call's reply");
    assert_eq!(slow.join().unwrap().unwrap(), b"slow");
    assert_eq!(link.call(b"after", None).result.unwrap(), b"after", "the session goes on");
    drop(link);
    assert_eq!(host.connections(), 1);
}

/// A slow host is no failure: the call waits for it, and the wait is blocked time
#[test]
fn a_slow_host_is_waited_for() {
    let host = TestHost::start(|mut stream| {
        let _ = read_frame(&mut stream, 64);
        while let Some(request) = read_frame(&mut stream, 64) {
            std::thread::sleep(Duration::from_millis(String::from_utf8_lossy(&request).parse().unwrap()));
            write_frame(&mut stream, &request);
        }
    });
    let link = link(&host);
    // (a PC that holds this thread up between its request and the wait takes that time off the wait: once more, with a host four times
    // as slow)
    let mut slow = 400;
    loop {
        let started = Instant::now();
        let called = link.call(slow.to_string().as_bytes(), None);
        let took = started.elapsed();
        assert_eq!(called.result.unwrap(), slow.to_string().as_bytes());
        assert!(took >= Duration::from_millis(slow * 7 / 8) && called.blocked <= took, "{took:?}, {:?} of it blocked", called.blocked);
        if called.blocked >= Duration::from_millis(slow * 7 / 8) {
            break;
        }
        assert!(slow < 20_000, "the wait is blocked time: {:?} of {slow} ms", called.blocked);
        slow *= 4;
    }
}

/// Calls from several threads share the connection, one at a time: each gets its own reply
#[test]
fn calls_from_several_threads_take_turns_on_one_connection() {
    let host = TestHost::start(echo(b"tok"));
    let link = Arc::new(link(&host));
    let threads: Vec<_> = (0..8)
        .map(|index| {
            let link = link.clone();
            std::thread::spawn(move || {
                for turn in 0..20 {
                    let request = format!("{index}-{turn}");
                    let reply = link.call(request.as_bytes(), None).result.unwrap();
                    assert_eq!(reply, request.bytes().rev().collect::<Vec<_>>());
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    drop(link);
    assert_eq!(host.connections(), 1);
}
