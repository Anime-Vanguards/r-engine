//! Geometry, navigation and interaction queries.

use r_engine_engine::{reflection, value};
use r_engine_engine::dom::in_base::InstanceId;
use r_engine_engine::in_base::ScriptError;
use r_engine_engine::reflection::{ClassId, NameId};
use r_engine_engine::{in_engine, scheduler};
use in_engine::{Engine, State};
use r_engine_engine::project;

pub mod cost {
    pub(crate) use r_engine_engine::cost::*;
    pub(crate) use r_engine_engine::playback::cost::in_sound;
    pub(crate) use in_sound::*;
}

pub mod instance {
    pub(crate) use r_engine_engine::instance::*;
    pub(crate) use r_engine_engine::scene::instance::in_world::raw_set;
}

pub mod lua {
    pub(crate) use r_engine_engine::lua::*;
    pub mod stubs {
        pub(crate) use r_engine_engine::playback::lua::stubs::in_sound;
        pub(crate) use in_sound::STUBS;
    }
}

mod meshes {
    pub(crate) use r_engine_kinds::meshes::in_kinds::UvTriangles;
}

mod meshes_collision {
    pub(crate) use r_engine_engine::spatial::meshes_collision::in_physics::{created_shape, created_triangles, install};
}

pub mod services {
    pub(crate) use r_engine_engine::services::in_engine::{MethodFn, find_service};
    pub mod tools {
        pub(crate) use r_engine_engine::playback::services::tools::in_sound;
        pub(crate) use in_sound::send_interaction;
    }
}

pub mod world {
    pub(crate) use r_engine_engine::scene::world::*;
    pub(crate) use r_engine_engine::world::in_engine::world_root_of;
    pub(crate) use r_engine_engine::spatial::world::in_physics::objects_arg;
    mod camera {
        pub(crate) use r_engine_engine::world::camera::in_engine::cast_name;
        pub(crate) use r_engine_engine::spatial::world::camera::in_physics::float_argument;
        pub(crate) use r_engine_engine::scene::world::camera::*;
    }
    mod character_mood {
    }
    pub mod csg;
    pub mod interact;
    pub mod navigation;
    mod parts {
        pub(crate) use r_engine_engine::spatial::world::parts::in_physics::object_argument;
    }
    pub mod region;
    pub mod terrain {
        pub(crate) use r_engine_engine::scene::world::terrain::*;
        pub(crate) use in_sound::{column, version};
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound;
    }
    pub mod terrain_saved {
        pub(crate) use r_engine_engine::scene::world::terrain_saved::*;
        pub mod in_sound;
    }
}
