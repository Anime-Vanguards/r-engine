//! The identifiers and helpers shared by Base, Solver and Profiler. This crate uses only the standard library.

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub mod env_track;
#[doc(hidden)]
pub mod ids;
#[doc(hidden)]
pub mod sort {
    pub mod order;
}
#[doc(hidden)]
pub mod testing;
