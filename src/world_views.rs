//! Camera and terrain property bindings.

pub mod cost {
    pub(crate) use r_engine_engine::members::cost::in_anim;
    pub(crate) use in_anim::*;
}
pub mod derived {
    pub(crate) use r_engine_engine::derived::*;
    pub(crate) use r_engine_engine::members::derived::in_anim;
    pub(crate) use crate::views::derived::in_anim::add_view;
}
pub(crate) use r_engine_engine::in_engine;
pub mod instance {
    pub(crate) use r_engine_engine::instance::*;
    pub(crate) use r_engine_engine::scene::instance::in_world::raw_set;
}
pub mod lua {
    pub(crate) use r_engine_engine::lua::*;
    pub mod convert {
        pub(crate) use r_engine_engine::lua::convert::*;
        pub(crate) use r_engine_engine::runtime::lua::convert::to_lua;
    }
}
pub mod services {
    pub mod context_actions {
        pub(crate) use r_engine_engine::members::services::context_actions::in_anim;
    }
    pub(crate) use r_engine_engine::members::services::in_anim;
    pub(crate) use r_engine_engine::services::in_engine;
}
pub(crate) use r_engine_engine::value;
pub mod world {
    pub use r_engine_engine::scene::world::*;
    pub mod camera {
        pub use r_engine_engine::scene::world::camera::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::views::world::frame;
        pub(crate) use r_engine_engine::value::Value;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::lua::in_luacore::raise;
        pub(crate) use r_engine_engine::lua::in_luacore::values;
        pub use r_engine_engine::spatial::world::camera::in_physics::float_argument;
        pub use r_engine_engine::runtime::world::camera::in_script::cast_name;
    }
    pub mod camera_moves {
        pub use crate::world::camera_moves::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::views::instance as core;
        pub(crate) use crate::views::world::camera;
        pub(crate) use crate::views::world::frame;
        pub(crate) use r_engine_engine::in_engine::Engine;
    }
    pub mod mouse {
        pub use r_engine_engine::scene::world::mouse::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::views::world::query;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::lua::instance_value;
    }
    pub mod parts {
        pub use r_engine_engine::scene::world::parts::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::views::world::frame;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::lua::in_luacore::Ret;
        pub(crate) use r_engine_engine::lua::in_luacore::values;
    }
    pub use r_engine_engine::spatial::world::query;
    pub use r_engine_kinds::world::terrain;
    pub mod terrain_cells {
        pub use crate::world::terrain_cells::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use r_engine_kinds::world::terrain::CELL;
    }
    pub mod terrain_colors {
        pub use crate::world::terrain_colors::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::views::lua::convert;
        pub(crate) use r_engine_engine::value::Value;
        pub(crate) use r_engine_engine::in_engine::Engine;
    }
    pub(crate) use r_engine_engine::services::in_engine::MethodFn;
}
