#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;

/// A loopback session of several clients: each verbose line says whose it is (a client's by its user id, the server's);
/// a run of one client's lines stay as they were
#[test]
#[allow(clippy::field_reassign_with_default)] // (`..Default::default()` would need the private fields)
fn a_session_of_several_clients_says_whose_each_verbose_line_is() {
    capture();
    let mut client = Output::default();
    client.verbose = true;
    client.side = Some("client");
    client.user_id = Some(93);
    client.add("print", "hello".into(), None, 0.0);
    let mut server = Output::default();
    server.verbose = true;
    server.side = Some("server");
    server.several = true;
    server.add("warn", "careful".into(), None, 0.0);
    let mut alone = Output::default();
    alone.verbose = true;
    alone.side = Some("server");
    alone.add("print", "one client".into(), None, 0.0);
    assert_eq!(take_captured(), "[client 93] hello\n[server] [warn] careful\none client\n");
}
