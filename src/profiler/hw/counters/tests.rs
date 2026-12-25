use super::*;

fn named(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

/// The fill counters are named for what they count, the old names still read them, and every default is known
#[test]
fn names_say_what_they_count_and_old_names_still_read() {
    assert_eq!(canonical("l1d-misses"), "demand-fills");
    assert_eq!(canonical("llc-misses"), "demand-fills-beyond-l3");
    assert_eq!(canonical("cycles"), "cycles");
    assert_eq!(source_of("l2-misses"), "REngineL2Misses", "an old name reads the source the service registered");
    assert_eq!(source_of("demand-fills-beyond-l2"), "REngineL2Misses");
    assert_eq!(source_of("instructions"), "InstructionRetired");
    assert_eq!(source_of("load-stall-cycles"), "REngineLoadStallCycles");
    assert_eq!(name_of("REngineL1dMisses"), "demand-fills");
    assert_eq!(name_of("DcacheMisses"), "DcacheMisses");
    assert_eq!(source_of("IcacheMisses"), "IcacheMisses", "any other name is a profile source of its own");
    assert!(DEFAULT_COUNTERS.iter().all(|name| known(name).is_some()));
    assert!(DEFAULT_COUNTERS.contains(&"load-stall-cycles"));
    // (no name a reader could take for a per-access miss count)
    assert!(KNOWN.iter().all(|known| !known.name.ends_with("-misses") || known.name == "branch-misses"));
    // every custom source is registered once, with a distinct event
    for (index, a) in KNOWN.iter().enumerate() {
        for b in &KNOWN[index + 1..] {
            assert_ne!(a.name, b.name);
            assert_ne!(a.source, b.source);
            assert!(a.custom.is_none() || a.custom != b.custom, "{} and {}", a.name, b.name);
        }
    }
}

/// The events are AMD's, as Linux perf's amdzen5 tables give them (execution.json, load-store.json)
#[test]
fn the_events_are_amds() {
    let event = |name: &str| known(name).and_then(|known| known.custom).map(|custom| (custom.event, custom.unit));
    assert_eq!(event("load-stall-cycles"), Some((0xD6, 0xA2)));
    assert_eq!(event("op-stall-cycles"), Some((0xD6, 0x02)));
    assert_eq!(event("no-retire-cycles"), Some((0xD6, 0x1B)));
    assert_eq!(event("miss-buffer-occupancy"), Some((0x5F, 0x00)));
    assert_eq!(event("miss-buffer-allocs"), Some((0x41, 0x0F)));
    assert_eq!(event("miss-buffer-allocs-ls"), Some((0x41, 0x07)));
    assert_eq!(event("miss-buffer-allocs-prefetch"), Some((0x41, 0x08)));
    assert_eq!(event("demand-fills"), Some((0x43, 0xFF)));
    assert_eq!(event("demand-fills-beyond-l2"), Some((0x43, 0xFE)));
    assert_eq!(event("demand-fills-beyond-l3"), Some((0x43, 0xDC)));
    assert_eq!(event("ls-dispatched"), Some((0x29, 0x07)));
}

/// The cost figures: the share of cycles stalled on loads, those cycles per thousand instructions; a miss's latency
/// and the misses outstanding (not costs); each needs both its counts and says nothing over a zero
#[test]
fn the_cost_figures_come_from_their_counts() {
    let names = named(&DEFAULT_COUNTERS);
    // a memory-bound stretch: 2,000 instructions in 10,000 cycles, 6,000 of them stalled on loads, 20 misses each
    // outstanding 400 cycles (8,000 summed), 30 branch misses
    let counts = [2000.0, 10000.0, 6000.0, 8000.0, 20.0, 30.0];
    let all = figures(&names, &counts);
    let get = |key: &str| all.iter().find(|figure| figure.key == key).map(|figure| figure.value);
    assert_eq!(get("IPC"), Some(0.2));
    assert_eq!(get(LOAD_STALL_SHARE), Some(0.6));
    assert_eq!(get(STALL_PER_THOUSAND), Some(3000.0));
    assert_eq!(get(MISS_LATENCY), Some(400.0));
    assert_eq!(get(MISSES_OUTSTANDING), Some(0.8));
    let cost = |key: &str| all.iter().find(|figure| figure.key == key).map(|figure| figure.cost);
    assert_eq!((cost(LOAD_STALL_SHARE), cost(STALL_PER_THOUSAND)), (Some(true), Some(true)), "the stall cycles are what memory cost");
    assert_eq!((cost(MISS_LATENCY), cost(MISSES_OUTSTANDING)), (Some(false), Some(false)), "a miss's latency says where it was served from, not what it cost");
    assert_eq!(get("branch misses per 1000 instructions"), Some(15.0));
    assert_eq!(get("miss buffers per 1000 instructions"), Some(10.0));
    assert!(all.iter().find(|figure| figure.key == LOAD_STALL_SHARE).is_some_and(|figure| figure.cost && figure.text() == "60.0 %"));
    assert_eq!(get("branch miss rate"), None, "no branches counted");
    assert!(figures(&names, &[0.0; 6]).is_empty(), "nothing over a zero");
}

/// A profile from before the rename still gets its figures: the fills by their old names
#[test]
fn old_profiles_get_the_fill_figures() {
    let names = named(&["instructions", "cycles", "l1d-misses", "l2-misses", "llc-misses", "branch-misses"]);
    let all = figures(&names, &[3000.0, 1000.0, 30.0, 3.0, 1.0, 6.0]);
    let get = |key: &str| all.iter().find(|figure| figure.key == key).map(|figure| figure.value);
    assert_eq!(get("IPC"), Some(3.0));
    assert_eq!(get("demand fills per 1000 instructions"), Some(10.0));
    assert_eq!(get("demand fills beyond L2, share"), Some(0.1));
    assert_eq!(get(LOAD_STALL_SHARE), None, "no stall counts in an old profile");
}
