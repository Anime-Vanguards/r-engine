//! The crate r-engine-assets, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};

pub(crate) use r_engine_engine::content_id;
pub(crate) use r_engine_engine::fetches;
pub(crate) use r_engine_engine::files;
pub mod images;
pub(crate) use r_engine_engine::in_base::state_dir;
pub(crate) use r_engine_engine::in_engine::Engine;
