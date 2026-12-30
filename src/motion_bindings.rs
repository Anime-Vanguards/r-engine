//! Constraint registration for the motion solver.

pub mod lua {
    pub(crate) use r_engine_engine::lua::*;
    pub mod convert {
        pub(crate) use r_engine_engine::runtime::lua::convert::to_lua;
    }
}
pub mod services {
    pub(crate) use r_engine_engine::members::services::in_anim;
    pub(crate) use crate::bindings::services::in_anim::method;
    pub(crate) use r_engine_engine::services::in_engine::getter;
}
pub(crate) use r_engine_engine::value;
pub mod world {
    pub use r_engine_engine::scene::world::*;
    pub mod joints {
        pub(crate) use r_engine_engine::world::joints::in_engine::world_root;
    }
    pub mod physics {
        pub use r_engine_engine::world::physics::*;
        pub mod constraints;
    }
}
pub(crate) use r_engine_engine::in_engine::Engine;
