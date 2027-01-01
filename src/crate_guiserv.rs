//! The crate r-engine-guiserv, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};

pub(crate) use r_engine_engine::boundary;
pub mod cost {
    pub use r_engine_engine::dispatch::cost::in_services::*;
    pub use r_engine_engine::cost::*;
}
pub(crate) use r_engine_engine::dom;
pub mod instance {
    pub(crate) use r_engine_engine::instance::*;
    pub(crate) use r_engine_engine::scene::instance::in_world::raw_set;
}
pub mod lua {
    pub use r_engine_engine::lua::*;
    pub use r_engine_engine::lua::arguments;
    pub mod bindable {
        pub(crate) use r_engine_engine::runtime::lua::bindable::*;
        pub(crate) use r_engine_engine::runtime::lua::bindable::in_script::key_name;
    }
    pub mod convert {
        pub(crate) use r_engine_engine::runtime::lua::convert::in_script::to_lua;
        pub(crate) use r_engine_engine::lua::convert::*;
        pub(crate) use r_engine_engine::lua::convert::in_luacore::leading_number;
    }
    pub mod instance {
        #[doc(hidden)]
        pub mod in_guiserv;
        pub(crate) use crate::lua::instance::in_guiserv::volume_for;
        pub(crate) use r_engine_engine::dom::in_base::InstanceId;
        pub(crate) use r_engine_engine::reflection::NameId;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::dispatch::lua::instance::in_services::get;
        pub(crate) use r_engine_engine::dispatch::lua::instance::in_services::write_plan;
        pub(crate) use r_engine_engine::dispatch::lua::instance::write_flags;
        pub(crate) use r_engine_engine::playback::lua::instance::in_sound::set_property;
    }
    pub use r_engine_engine::lua::raw;
    pub use r_engine_engine::runtime::lua::types;
}
pub(crate) use r_engine_engine::reflection;
pub(crate) use r_engine_engine::scheduler;
pub mod services {
    pub use r_engine_engine::dispatch::services::*;
    pub mod input_actions;
    pub mod localization;
    pub mod tween;
    pub(crate) use r_engine_engine::lua::Args;
    pub(crate) use r_engine_engine::lua::in_luacore::values;
    pub(crate) use r_engine_engine::playback::lua::instance::in_sound::set_property;
}
pub(crate) use r_engine_engine::sort;
#[doc(hidden)]
pub use services::input_actions::history::{FixedPacket, InputSnapshot};
pub(crate) use r_engine_engine::testing;
pub(crate) use r_engine_engine::value;
pub mod world {
    pub mod gravity {
        pub(crate) use r_engine_engine::dispatch::world::gravity::in_services::placed_member;
        pub(crate) use r_engine_engine::dispatch::world::gravity::in_services::placed_read_charged;
    }
    pub(crate) use r_engine_engine::playback::world::sound;
}
pub(crate) use r_engine_engine::dom::in_base::InstanceId;
pub(crate) use r_engine_engine::in_base::Extension;
pub(crate) use r_engine_engine::in_base::ScriptError;
pub(crate) use r_engine_engine::reflection::ClassId;
pub(crate) use r_engine_engine::reflection::K;
pub(crate) use r_engine_engine::reflection::NameId;
pub(crate) use r_engine_engine::in_engine::Engine;
pub(crate) use r_engine_engine::in_engine::State;
