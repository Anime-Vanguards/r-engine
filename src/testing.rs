//! Whether this process is a program of r-engine's own tests. The library is compiled once, for the program and for the tests that are crates of
//! their own (crates/r-engine-tests-*): what it does or counts only for a test it asks here, where it had `cfg(test)`.
//!
//! Nothing a user or a run can set turns it on: only a program that links `tests/mode` has it on, from before `main`. The programs people,
//! landings and parity runs start don't, and src/main.rs stops at once if it is on.

use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

/// Whether a test runs this
#[inline(always)]
#[doc(hidden)]
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// (tests/mode, before `main`)
#[doc(hidden)]
pub fn turn_on() {
    ON.store(true, Ordering::Relaxed);
}
