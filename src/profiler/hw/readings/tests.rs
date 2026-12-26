use super::*;

fn slice(start: i64, end: i64, count: u64) -> Slice {
    let mut counts = [0; MAX_COUNTERS];
    counts[0] = count;
    counts[1] = count * 10;
    Slice { cpu: 0, start, end, counts }
}

/// A slice that ends at a reading's switch is the window's that reading ends; one the thread was preempted out of
/// before the reading is the same window's; what came before the first reading and after the last stay apart.
#[test]
fn slices_split_at_their_readings_switches() {
    let readings = [100, 200, 300];
    // (out of order: the service gives them by CPU)
    let slices = [slice(205, 301, 4), slice(50, 101, 1), slice(310, 400, 5), slice(155, 201, 3), slice(105, 150, 2)];
    let split = split(&readings, &slices, 5);
    assert_eq!(split.windows.len(), 3);
    assert_eq!(split.windows[0][0], 1, "the slice the first reading ended");
    assert_eq!(split.windows[1][0], 2 + 3, "preempted once, then the reading's own switch");
    assert_eq!(split.windows[2][0], 4);
    assert_eq!(split.windows[2][1], 40, "every counter splits the same way");
    assert_eq!(split.after[0], 5);
    assert_eq!(split.matched, 3);
}

/// A reading that found no switch of its own (its events lost) leaves its window empty and the next one takes both;
/// nothing is lost or counted twice, and the unmatched reading is told apart.
#[test]
fn a_reading_without_its_switch_shares_the_next_ones() {
    let readings = [100, 200, 300];
    let slices = [slice(0, 101, 1), slice(105, 301, 7)];
    let split = split(&readings, &slices, 5);
    assert_eq!(split.windows.iter().map(|w| w[0]).collect::<Vec<_>>(), [1, 0, 7]);
    assert_eq!(split.matched, 2, "the reading at 200 had no switch within 5 ticks");
    let total: u64 = split.windows.iter().map(|w| w[0]).sum::<u64>() + split.after[0];
    assert_eq!(total, 8);
}

/// No slices: every window is empty; no readings: everything is after
#[test]
fn empty_inputs() {
    let none = split(&[1, 2], &[], 5);
    assert_eq!((none.windows.len(), none.matched), (2, 0));
    let all_after = split(&[], &[slice(0, 10, 3)], 5);
    assert_eq!(all_after.after[0], 3);
}
