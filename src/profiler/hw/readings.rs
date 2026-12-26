//! Splits a thread's slices (protocol.rs: each stretch it ran on a CPU, with what the counters counted meanwhile) at the
//! readings it took. A reading is a moment the thread made itself switch out (client.rs [`super::client::Reader`]): the
//! slice that ends right after it ends at the reading, so the counts between two readings are exactly the slices that
//! ended between their switches. Shared with tools/hw-counters (its probe), so it uses nothing but std.

use super::protocol::{MAX_COUNTERS, Slice};

pub type Counts = [u64; MAX_COUNTERS];

pub fn add(total: &mut Counts, counts: &Counts) {
    for (total, count) in total.iter_mut().zip(counts) {
        *total = total.wrapping_add(*count);
    }
}

/// What a thread counted between its readings
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Split {
    /// One entry per reading: `windows[k]` is what the thread counted from reading k-1's switch to reading k's
    /// (`windows[0]`: before the first reading)
    pub windows: Vec<Counts>,
    /// What it counted after the last reading's switch
    pub after: Counts,
    /// Readings whose switch came within the tolerance (a reading that found no switch of its own shares the next one's)
    pub matched: usize,
}

/// Splits `slices` (any order) at `readings` (increasing, in the slices' clock). A reading's switch is the first slice
/// end at or after it; it matched when that came within `tolerance` ticks.
pub fn split(readings: &[i64], slices: &[Slice], tolerance: i64) -> Split {
    let mut ends: Vec<(i64, usize)> = slices.iter().enumerate().map(|(index, slice)| (slice.end, index)).collect();
    // std's sort, not crate::sort: tools/hw-counters compiles this file into a crate of its own (its main.rs #[path])
    ends.sort_unstable();
    // each reading's switch: the first slice end at or after it
    let mut boundaries = Vec::with_capacity(readings.len());
    let mut matched = 0;
    let mut next = 0;
    for &reading in readings {
        while next < ends.len() && ends[next].0 < reading {
            next += 1;
        }
        let boundary = ends.get(next).map_or(i64::MAX, |end| end.0);
        if boundary != i64::MAX && boundary - reading <= tolerance {
            matched += 1;
        }
        boundaries.push(boundary);
    }
    let mut split = Split { windows: vec![[0; MAX_COUNTERS]; readings.len()], after: [0; MAX_COUNTERS], matched };
    for &(end, index) in &ends {
        // the first reading whose switch is at or after the slice's end; when later readings share that switch (theirs
        // was not seen), the last of them: the slice is known to have ended before that one's reading, not the first's
        let mut window = boundaries.partition_point(|&boundary| boundary < end);
        if let Some(&boundary) = boundaries.get(window) {
            window = boundaries.partition_point(|&other| other <= boundary) - 1;
        }
        match split.windows.get_mut(window) {
            Some(counts) => add(counts, &slices[index].counts),
            None => add(&mut split.after, &slices[index].counts),
        }
    }
    split
}
