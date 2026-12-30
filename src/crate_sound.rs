//! The crate r-engine-sound, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

use r_engine_base::{content_id, files, reflection, sort, value};
use r_engine_base::dom::in_base::InstanceId;
use r_engine_base::in_base::{ScriptError, state_dir};
use r_engine_base::reflection::{ClassId, NameId, Reflection};
use r_engine_engine::{dom, fetches, in_engine, scheduler};
use in_engine::{Engine, State};
use r_engine_kinds::player_scripts::in_kinds as player_scripts;
use r_engine_project::project;

pub mod sound_length;

pub mod cost {
    pub use r_engine_base::cost::*;
    #[doc(hidden)]
    pub mod in_sound;
    pub use in_sound::*;
}

pub mod instance {
    use crate::{Reflection, State};
    use r_engine_luacore::instance::in_luacore::{MOVE_SOUNDS, SCRATCH_CAP};
    pub(crate) use r_engine_engine::instance::*;
    pub(crate) use r_engine_world::instance::in_world::raw_set;
    pub mod in_sound;
}

pub mod loopback {
    pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
    pub mod remotes {
        use super::Side;
        use crate::{Engine, InstanceId, value::Value};
        use r_engine_engine::loopback::bridge::Msg;
        use r_engine_kinds::loopback::replicate::in_kinds::To;
        pub mod in_sound;
        pub(crate) use in_sound::fire_on_copies;
    }
    pub mod replicate {
        pub(crate) use r_engine_engine::loopback::replicate::in_engine::Change;
    }
}

pub mod lua {
    pub use r_engine_engine::lua::*;
    pub mod instance {
        pub mod in_sound {
            pub use r_engine_world::instance::in_world::set_property;
        }
        pub(crate) use in_sound::set_property;
    }
    pub mod stubs {
        pub mod in_sound;
        pub(crate) use in_sound::STUBS;
    }
    pub mod types {
        pub(crate) use r_engine_kinds::lua::types::in_kinds::LEnumItem;
    }
}

mod meshes {
    pub(crate) use r_engine_kinds::meshes::in_kinds::UvTriangles;
}

mod meshes_collision {
    pub(crate) use r_engine_physics::meshes_collision::in_physics::{created_shape, created_triangles, install};
}

pub mod services {
    pub(crate) use r_engine_engine::services::in_engine::{GetterFn, MethodFn, find_service};
    pub mod tools {
        use crate::{InstanceId, State};
        use r_engine_engine::loopback::bridge::Msg;
        use r_engine_kinds::loopback::bridge::in_kinds::ToolAct;
        pub mod in_sound;
        pub(crate) use in_sound::send_interaction;
    }
}

pub mod world {
    pub(crate) use r_engine_world::world::*;
    pub(crate) use r_engine_engine::world::in_engine::{model_pivot, world_root_of};
    pub(crate) use r_engine_physics::world::in_physics::objects_arg;
    mod camera {
        pub(crate) use r_engine_engine::world::camera::in_engine::cast_name;
        pub(crate) use r_engine_physics::world::camera::in_physics::float_argument;
        pub(crate) use r_engine_world::world::camera::*;
    }
    mod character_mood {
        pub(crate) use r_engine_world::world::character_mood::in_world::changed;
    }
    pub mod character_sounds;
    pub mod csg;
    pub mod interact;
    pub mod navigation;
    mod parts {
        pub(crate) use r_engine_physics::world::parts::in_physics::object_argument;
    }
    pub mod region;
    pub mod sound;
    pub mod terrain {
        pub(crate) use r_engine_world::world::terrain::*;
        pub(crate) use in_sound::{column, version};
        pub mod in_sound;
    }
    pub mod terrain_saved {
        pub(crate) use r_engine_world::world::terrain_saved::*;
        pub mod in_sound;
    }
}
