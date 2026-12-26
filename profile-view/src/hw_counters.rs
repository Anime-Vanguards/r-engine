//! The hardware counters by name, their old names and the figures derived from their counts: the engine's own table
//! (src/profiler/hw/counters.rs) and its tests, so the viewer names and derives them as the profile did

pub use table::*;

#[path = "../../src/profiler/hw/counters.rs"]
#[allow(dead_code)]
mod table;
#[cfg(test)]
#[path = "../../src/profiler/hw/counters/tests.rs"]
mod tests;
