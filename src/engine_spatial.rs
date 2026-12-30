//! Broadphase, joints and shape queries shared by world queries and simulation.

pub(crate) use r_engine_vm::boundary;
pub mod cost {
    pub use r_engine_vm::cost::*;
    #[doc(hidden)]
    pub mod in_physics;
    pub use in_physics::*;
}
pub mod dom {
    pub(crate) use r_engine_vm::dom::in_base::clear_set;
    pub(crate) use crate::dom::*;
}
pub(crate) use r_engine_vm::env_track;
pub(crate) use crate::instance;
pub mod loopback {
    pub mod replicate {
        pub(crate) use crate::loopback::replicate::in_engine::Change;
    }
}
pub mod lua {
    pub(crate) use crate::lua::*;
    pub mod types {
        pub(crate) use r_engine_kinds::lua::types::in_kinds::LEnumItem;
    }
}
pub mod meshes_collision {
    pub use r_engine_kinds::meshes_collision::*;
    #[doc(hidden)]
    pub mod in_physics;
    pub mod query;
    pub mod ray;
    pub mod saved;
    pub(crate) use crate::spatial::meshes_collision::in_physics::box_half;
    pub(crate) use crate::spatial::meshes_collision::in_physics::colliders;
    pub(crate) use crate::spatial::meshes_collision::in_physics::geometry;
    pub(crate) use crate::spatial::meshes_collision::in_physics::has_indexed_meshes;
    pub(crate) use crate::spatial::meshes_collision::in_physics::ray_geometry;
    pub(crate) use crate::meshes_collision::in_engine::Meshes;
    pub(crate) use crate::meshes_collision::in_engine::changed;
    pub(crate) use crate::meshes_collision::in_engine::query_bounds;
    pub(crate) use r_engine_kinds::meshes_collision::created::Created;
    pub(crate) use r_engine_kinds::meshes_collision::created::Fidelity;
    pub(crate) use r_engine_solver::world::physics::collide::poly::Hull;
}
pub(crate) use crate::profiler;
pub(crate) use r_engine_vm::reflection;
pub mod scheduler {
    pub use crate::scheduler::*;
    #[doc(hidden)]
    pub mod in_physics;
    pub(crate) use crate::in_engine::Engine;
}
pub mod services {
    pub mod physics {
        #[doc(hidden)]
        pub mod in_physics;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::services::physics::in_engine::Groups;
        pub(crate) use crate::services::physics::in_engine::query_mask;
    }
    pub mod starting {
        #[doc(hidden)]
        pub mod in_physics;
        pub(crate) use crate::spatial::dom::flags;
        pub(crate) use crate::spatial::instance as core;
        pub(crate) use crate::spatial::services::starting::in_physics::terrain;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::Reflection;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::in_engine::State;
    }
    pub(crate) use crate::services::in_engine::MethodFn;
}
pub(crate) use r_engine_vm::sort;
pub(crate) use r_engine_vm::testing;
pub(crate) use r_engine_vm::value;
pub mod world {
    pub mod box_cast;
    pub mod broadphase;
    pub mod camera {
        #[doc(hidden)]
        pub mod in_physics;
        pub(crate) use crate::spatial::world::camera::in_physics::float_argument;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::lua::Args;
        pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        pub(crate) use crate::world::camera::in_engine as in_script;
        pub(crate) use in_script::cast_name;
    }
    pub mod convex {
        pub(crate) use r_engine_kinds::world::convex::in_kinds::sweep_sphere_triangle;
        pub(crate) use r_engine_solver::world::convex::*;
    }
    pub mod frame {
        #[doc(hidden)]
        pub mod in_physics;
        pub(crate) use crate::spatial::world::frame::in_physics::stored_transform;
        pub(crate) use crate::spatial::world::frame::in_physics::translation;
        pub(crate) use r_engine_kinds::world::frame::in_kinds::affine_of;
        pub(crate) use r_engine_kinds::world::frame::in_kinds::cframe_value;
        pub(crate) use r_engine_kinds::world::frame::in_kinds::vector_of;
        pub(crate) use r_engine_kinds::world::frame::in_project::stored_rotation;
    }
    pub mod gravity {
        #[doc(hidden)]
        pub mod in_physics;
        pub(crate) use crate::spatial::world::gravity::in_physics::hold_path;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use crate::in_engine::State;
        pub(crate) use crate::world::gravity::in_engine::hold;
    }
    pub(crate) use r_engine_solver::world::grid;
    #[doc(hidden)]
    pub mod in_physics;
    pub mod joints;
    pub mod parts {
        #[doc(hidden)]
        pub mod in_physics;
        pub(crate) use crate::spatial::world::parts::in_physics::object_argument;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use crate::lua::Args;
        pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise;
    }
    pub mod physics {
        pub use crate::world::physics::*;
        pub mod body {
            pub(crate) use crate::world::physics::body::in_engine;
            pub(crate) use r_engine_solver::world::physics::body::*;
        }
        pub mod collide {
            pub(crate) use r_engine_solver::world::physics::collide::*;
            pub(crate) use r_engine_solver::world::physics::collide::proximity::Proximity;
            pub(crate) use r_engine_solver::world::physics::collide::proximity::closest_features;
            pub(crate) use r_engine_solver::world::physics::collide::proximity::level_sheet;
            pub(crate) use r_engine_solver::world::physics::collide::proximity::point_cast;
            pub(crate) use r_engine_solver::world::physics::collide::proximity::point_cast_axis;
            pub(crate) use r_engine_solver::world::physics::collide::proximity::proximity;
            pub(crate) use r_engine_solver::world::physics::collide::proximity::query_primitive;
        }
        pub mod events {
            #[doc(hidden)]
            pub mod in_physics;
            pub(crate) use crate::spatial::world::physics::events::in_physics::finish_placements;
            pub(crate) use crate::spatial::world::physics::events::in_physics::has_placements;
            pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        }
        #[doc(hidden)]
        pub mod in_physics;
        pub(crate) use crate::spatial::world::query;
        pub(crate) use crate::in_engine::State;
    }
    pub mod query;
    pub mod round;
    pub mod terrain {
        pub use r_engine_kinds::world::terrain::*;
        #[doc(hidden)]
        pub mod in_physics;
        pub(crate) use crate::spatial::world::terrain::in_physics::ray;
        pub(crate) use crate::spatial::world::terrain::in_physics::sweep;
    }
    pub mod terrain_surface;
    pub(crate) use crate::spatial::lua::convert;
    pub(crate) use crate::spatial::world::in_physics::cframe_arg;
    pub(crate) use crate::spatial::world::in_physics::objects_arg;
    pub(crate) use crate::spatial::world::in_physics::terrain;
    pub(crate) use crate::spatial::world::in_physics::vector_arg;
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    pub(crate) use r_engine_vm::value::Value;
    pub(crate) use crate::in_engine::Engine;
    pub(crate) use crate::lua::Args;
    pub(crate) use crate::world::in_engine::cframe_name;
    pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
    pub(crate) use r_engine_luacore::lua::in_luacore::raise;
}
pub(crate) use r_engine_vm::dom::in_base::InstanceId;
pub(crate) use r_engine_vm::in_base::Extension;
pub(crate) use r_engine_vm::reflection::ClassId;
pub(crate) use r_engine_vm::reflection::K;
pub(crate) use r_engine_vm::reflection::NameId;
pub(crate) use r_engine_vm::reflection::Reflection;
pub(crate) use crate::in_engine::Engine;
pub(crate) use crate::in_engine::Hooks;
pub(crate) use crate::in_engine::State;
