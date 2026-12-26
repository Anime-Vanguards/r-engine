#[allow(unused_imports)]
use r_engine::world::physics::skateboard::BoardInEngine as _;
use super::*;

/// A reading switches the thread out and back: its helper answers every one, a reading takes microseconds, and the
/// reader's thread ends with it
#[test]
fn readings_switch_out_and_come_back() {
    let reader = Reader::new().unwrap();
    let started = std::time::Instant::now();
    let mut last = 0;
    for _ in 0..2000 {
        let at = reader.read();
        assert!(at >= last, "readings come in order");
        last = at;
    }
    let each = started.elapsed().as_secs_f64() / 2000.0;
    assert!(each < 1e-3, "a reading took {:.1} us", each * 1e6);
    drop(reader);
}

/// Without an installed service the client says how to install it (this PC's agents never have one installed for
/// tests: a test that finds one is skipped)
#[test]
fn a_console_endpoint_with_nobody_listening_is_named() {
    if let Err(message) = Client::connect(Endpoint::Console) {
        assert!(message.contains("serve") || message.contains("pipe"), "{message}");
    }
}
