//! The crate r-engine-physics, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};

pub mod cost {
    pub mod in_guiserv;
    pub(crate) use in_guiserv::*;
    pub(crate) use r_engine_engine::dispatch::cost::in_services::*;
}
pub mod dom {
    pub(crate) use r_engine_engine::dom::in_base::clear_map;
}
pub mod lua {
    pub(crate) use r_engine_engine::lua::*;
    pub(crate) use r_engine_engine::lua::convert;
    pub mod instance {
        pub(crate) use r_engine_engine::playback::lua::instance::in_sound::set_property;
    }
}
pub mod services {
    pub use r_engine_engine::dispatch::services::*;
    pub mod physics;
    pub(crate) use r_engine_engine::lua::in_luacore::values;
}
pub(crate) use r_engine_engine::value;
pub mod world {
    pub mod joints {
        mod check;
        pub use check::check_index;
        mod install;
        pub use install::install;
        pub mod step;
    }
    pub mod camera {
        pub(crate) use r_engine_engine::runtime::world::camera::in_script::cast_name;
    }
}
pub(crate) use r_engine_engine::dom::in_base::InstanceId;
pub(crate) use r_engine_engine::reflection::NameId;
pub(crate) use r_engine_engine::in_engine::Engine;
pub(crate) use r_engine_engine::in_engine::State;
