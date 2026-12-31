//! The crate r-engine-sound, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};

pub(crate) use r_engine_engine::dom;
pub(crate) use r_engine_engine::lua;
pub mod services {
    pub(crate) use r_engine_engine::dispatch::services::*;
    pub(crate) use r_engine_engine::audio::services::audio;
}
pub(crate) use r_engine_engine::sound_wave;
pub mod world {
    pub use r_engine_engine::scene::world::*;
    pub mod sound {
        pub mod in_services;
        use in_services::loudness;
        pub use r_engine_engine::playback::world::sound::*;
        #[doc(hidden)]
        pub mod in_guiserv;
        pub(crate) use r_engine_engine::playback::world::sound::playback::asset_file;
        pub(crate) use r_engine_engine::playback::world::sound::playback::state_of;

        pub(crate) use r_engine_engine::dom::in_base::InstanceId;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::world::sound::in_engine::DefaultGetters;
    }
}
