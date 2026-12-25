#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
use super::*;

fn id(index: u32) -> InstanceId {
    InstanceId { index, generation: 1 }
}

/// `R_ENGINE_LOOPBACK_THREADS=1` seals batches in the Send form; unset, they keep their messages
#[test]
fn the_threads_switch_turns_the_send_form_on() {
    assert!(!crosses());
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_THREADS", Some("1"))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    assert!(crosses());
}

/// One frame each way: one view, every change seen at once by both sides
#[test]
fn one_view_sees_changes_at_once() {
    let mut ids = Ids::new(false);
    ids.pair(id(1), id(2));
    assert_eq!(ids.to_server.get(id(2)), Some(id(1)));
    ids.forget_server(id(1));
    assert_eq!(ids.to_client.get(id(1)), None);
}

/// A split pair's two bridges, as loopback/mod.rs link makes them at CLIENT_LATENCY=2
fn halves() -> (Bridge, Bridge) {
    let (server, client) = (Bridge::new(1), Bridge::new(1));
    for half in [&server, &client] {
        half.set_split(true);
        half.ids.borrow_mut().journal = Some(Vec::new());
    }
    (server, client)
}

/// `side` starts a frame: how many messages are due for it now
fn begin_frame(bridge: &Bridge, side: Side) -> Option<usize> {
    let frame = bridge.frames[side.index()].get() + 1;
    bridge.frames[side.index()].set(frame);
    let due = bridge.streams[side.other().index()].borrow_mut().take_due_raw(frame, &mut crate::loopback::sendable::Making::new(None));
    due.map(|due| match due {
        Due::Owned(messages) => messages.len(),
        _ => panic!("more than one batch due, or a shared one"),
    })
}

/// A boundary: the server's bridge hands over first, then the client's (loopback/mod.rs boundary)
fn boundary(server: &Bridge, client: &Bridge) -> bool {
    client.arrive(server.depart(Side::Server));
    server.arrive(client.depart(Side::Client))
}

/// Split: a side's change of the pairs is its own at once and the other side's at the boundary, in order
#[test]
fn split_views_take_the_other_sides_changes_at_the_boundary() {
    let (server, client) = halves();
    for half in [&server, &client] {
        half.ids.borrow_mut().pair_both(id(9), id(9));
    }
    client.ids.borrow_mut().pair(id(1), id(2));
    server.ids.borrow_mut().forget_server(id(9));
    assert_eq!(client.ids.borrow().to_server.get(id(2)), Some(id(1)));
    assert_eq!(server.ids.borrow().to_server.get(id(2)), None);
    assert_eq!(server.ids.borrow().to_client.get(id(9)), None);
    assert_eq!(client.ids.borrow().to_client.get(id(9)), Some(id(9)));
    // (a client slot freed and made again in one frame: the server's view takes both, in order)
    client.ids.borrow_mut().forget_client(id(2));
    let again = InstanceId { index: 2, generation: 2 };
    client.ids.borrow_mut().pair(id(3), again);
    boundary(&server, &client);
    for half in [&server, &client] {
        let ids = half.ids.borrow();
        assert_eq!(ids.to_server.get(id(2)), None);
        assert_eq!(ids.to_server.get(again), Some(id(3)));
        assert_eq!(ids.to_client.get(id(9)), None);
    }
}

/// Split: what a side sealed is due at the other side's frame after its last started one, as in one bridge; the counts add up
#[test]
fn split_batches_are_due_as_in_one_bridge() {
    let (server, client) = halves();
    let message = || Msg::Destroy { id: id(5) };
    // (frame 1: each side takes what is due, the server sends, both seal)
    assert!(begin_frame(&server, Side::Server).is_none());
    assert!(begin_frame(&client, Side::Client).is_none());
    server.send(Side::Server, message());
    client.send(Side::Client, message());
    server.seal(Side::Server);
    client.seal(Side::Client);
    assert!(!boundary(&server, &client));
    // (frame 2: each takes the other's frame-1 batch)
    for (half, side) in [(&server, Side::Server), (&client, Side::Client)] {
        assert_eq!(begin_frame(half, side), Some(1), "{side:?}");
    }
    for half in [&server, &client] {
        assert_eq!(half.stats.borrow().messages, [1, 1]);
    }
}

/// Split: a cut-off the server makes reaches the client at the boundary, dropping what the client sent in that frame; batches
/// sealed before still arrive. A client that closes its own connection hears nothing the server sealed after, and the server
/// learns it at the boundary (once).
#[test]
fn split_cut_offs_cross_at_the_boundary() {
    let (server, client) = halves();
    server.send(Side::Server, Msg::Destroy { id: id(1) });
    server.seal(Side::Server);
    server.cut_off();
    client.send(Side::Client, Msg::Destroy { id: id(2) });
    assert!(!client.cut.get());
    client.arrive(server.depart(Side::Server));
    assert!(client.cut.get());
    client.seal(Side::Client);
    server.arrive(client.depart(Side::Client));
    assert!(begin_frame(&client, Side::Client).is_some());
    assert!(begin_frame(&server, Side::Server).is_none());

    let (server, client) = halves();
    client.close();
    server.send(Side::Server, Msg::Destroy { id: id(1) });
    server.seal(Side::Server);
    client.arrive(server.depart(Side::Server));
    assert!(server.arrive(client.depart(Side::Client)));
    assert!(server.cut.get());
    assert!(begin_frame(&client, Side::Client).is_none());
    assert!(!boundary(&server, &client));
}
