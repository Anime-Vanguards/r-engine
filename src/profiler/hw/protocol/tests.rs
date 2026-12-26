#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
use super::*;

fn round_trip_reply(reply: &Reply) -> Reply {
    let bytes = reply.encode();
    let (kind, body) = read_message(&mut &bytes[..], MAX_REPLY_BYTES).unwrap();
    Reply::decode(kind, &body).unwrap()
}

/// Every message reads back as it was written, slices' counts included (as many as the request's counters)
#[test]
fn messages_round_trip() {
    let start = Request::Start { version: VERSION, counters: vec!["InstructionRetired".into(), "REngineL2Misses".into()], threads: vec![42, 7] };
    for request in [start, Request::Stop] {
        let bytes = request.encode();
        let (kind, body) = read_message(&mut &bytes[..], MAX_REQUEST_BYTES).unwrap();
        assert_eq!(Request::decode(kind, &body).unwrap(), request);
    }
    let started = Reply::Started { version: VERSION, sources: vec!["TotalCycles".into()], qpc_frequency: 10_000_000, notes: vec!["registered".into()] };
    assert_eq!(round_trip_reply(&started), started);
    assert_eq!(round_trip_reply(&Reply::Error("no".into())), Reply::Error("no".into()));
    let mut counts = [0u64; MAX_COUNTERS];
    counts[0] = u64::MAX;
    counts[1] = 3;
    let results = Results {
        counters: 2,
        threads: vec![Thread { id: 9, registered: true, slices: vec![Slice { cpu: 31, start: -5, end: i64::MAX, counts }] }, Thread { id: 10, registered: false, slices: Vec::new() }],
        switches: 1 << 40,
        without_counters: 2,
        lost_events: 3,
        lost_buffers: 4,
        notes: vec!["a".into(), "é".into()],
    };
    assert_eq!(round_trip_reply(&Reply::Results(results.clone())), Reply::Results(results));
}

/// A message that lies about its lengths is refused before anything is allocated for it
#[test]
fn a_message_that_lies_is_refused() {
    // a list of 2^32-1 threads in a few bytes
    let mut writer = Writer::new(REQUEST_START);
    writer.u32(VERSION);
    writer.u32(0);
    writer.u32(u32::MAX);
    let bytes = writer.finish();
    let (kind, body) = read_message(&mut &bytes[..], MAX_REQUEST_BYTES).unwrap();
    assert!(Request::decode(kind, &body).unwrap_err().contains("longer than its message"));
    // a message longer than the reader takes, and one that ends early
    let mut big = [0u8; 8];
    big[..4].copy_from_slice(&(MAX_REQUEST_BYTES + 1).to_le_bytes());
    assert!(read_message(&mut &big[..], MAX_REQUEST_BYTES).is_err());
    assert!(Request::decode(REQUEST_START, &[1, 0]).is_err());
    // bytes after the fields, and a kind nobody sends
    assert!(Request::decode(REQUEST_STOP, &[0]).is_err());
    assert!(Reply::decode(99, &[]).is_err());
}

/// Names: the known ones read their source (old names the same source), any other is a source of its own
#[test]
fn counter_names_map_to_sources() {
    assert_eq!(source_of("instructions"), "InstructionRetired");
    assert_eq!(source_of("llc-misses"), "REngineLlcMisses");
    assert_eq!(source_of("demand-fills-beyond-l3"), "REngineLlcMisses");
    assert_eq!(source_of("load-stall-cycles"), "REngineLoadStallCycles");
    assert_eq!(source_of("IcacheMisses"), "IcacheMisses");
    assert_eq!(name_of("REngineL2Misses"), "demand-fills-beyond-l2");
    assert_eq!(name_of("DcacheMisses"), "DcacheMisses");
    assert!(DEFAULT_COUNTERS.iter().all(|name| known(name).is_some()));
}
