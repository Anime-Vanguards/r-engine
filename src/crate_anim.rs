//! The crate r-engine-anim, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};

pub mod animation;
pub(crate) use r_engine_engine::boundary;
pub(crate) use r_engine_engine::content_id;
pub mod cost {
    pub(crate) use r_engine_engine::cost::*;
    pub(crate) use r_engine_engine::members::cost::in_anim;
    pub(crate) use in_anim::*;
}
pub(crate) use r_engine_engine::dom;
pub(crate) use r_engine_engine::fetches;
pub(crate) use r_engine_engine::files;
pub(crate) use r_engine_engine::instance;
pub mod loopback {
    pub mod replicate {
        pub(crate) use r_engine_engine::members::loopback::replicate::in_anim;
        pub(crate) use crate::loopback::replicate::in_anim::track_changed;
    }
    pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
}
pub mod lua {
    pub(crate) use r_engine_engine::lua::*;
    pub mod convert {
        pub(crate) use r_engine_engine::lua::convert::*;
        pub(crate) use r_engine_engine::runtime::lua::convert::to_lua;
    }
    pub mod curve_keys {
        pub(crate) use r_engine_engine::members::lua::curve_keys::in_anim;
        pub(crate) use crate::lua::curve_keys::in_anim::LRotationCurveKey;
    }
    pub mod instance {
        pub(crate) use r_engine_engine::scene::instance::in_world::set_property;
    }
    pub mod modules {
        pub mod store {
            pub(crate) use r_engine_kinds::lua::modules::store::*;
            pub(crate) use r_engine_engine::runtime::lua::modules::store::in_script::derived_store;
        }
    }
}
pub(crate) use r_engine_engine::profiler;
pub mod project {
    pub(crate) use r_engine_engine::project::in_engine::warn_notes;
    pub(crate) use r_engine_engine::project::*;
}
pub(crate) use r_engine_engine::reflection;
pub mod services {
    pub(crate) use r_engine_engine::members::services::in_anim;
    pub mod tween {
        pub(crate) use r_engine_engine::members::services::tween::in_anim;
        pub(crate) use crate::services::tween::in_anim::cast_name;
        pub(crate) use crate::services::tween::in_anim::enum_arg;
    }
    pub(crate) use crate::services::in_anim::FIRST;
    pub(crate) use crate::services::in_anim::method;
    pub(crate) use crate::services::in_anim::strings;
    pub(crate) use r_engine_engine::services::in_engine::Behaviors;
    pub(crate) use r_engine_engine::services::in_engine::MethodFn;
}
pub(crate) use r_engine_engine::signal;
pub(crate) use r_engine_engine::sort;
pub(crate) use r_engine_engine::testing;
pub(crate) use r_engine_engine::value;
pub mod world {
    pub(crate) use r_engine_engine::scene::world::*;
    pub mod character_mood {
        pub(crate) use r_engine_engine::scene::world::character_mood::in_world::is_default;
    }
    pub mod gravity {
        pub(crate) use r_engine_engine::members::world::gravity::in_anim;
        pub(crate) use crate::world::gravity::in_anim::assembly_centre;
        pub(crate) use crate::world::gravity::in_anim::assembly_motion_at;
    }
    pub mod joints {
        pub(crate) use r_engine_engine::spatial::world::joints::*;
        pub(crate) use r_engine_engine::scene::world::joints::in_world;
    }
}
pub(crate) use r_engine_engine::dom::in_base::InstanceId;
pub(crate) use r_engine_engine::in_base::Extension;
pub(crate) use r_engine_engine::in_base::ScriptError;
pub(crate) use r_engine_engine::in_base::state_dir;
pub(crate) use r_engine_engine::in_base::try_state_dir;
pub(crate) use r_engine_engine::reflection::ClassId;
pub(crate) use r_engine_engine::reflection::K;
pub(crate) use r_engine_engine::reflection::NameId;
pub(crate) use r_engine_engine::reflection::Reflection;
pub(crate) use r_engine_engine::in_engine::Engine;
pub(crate) use r_engine_engine::in_engine::Hooks;
pub(crate) use r_engine_engine::in_engine::State;
