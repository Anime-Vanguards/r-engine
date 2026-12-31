//! The crate r-engine-motion, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};
#[doc(hidden)]
pub use world::gravity::replay::FlightInputs;

pub(crate) use r_engine_engine::boundary;
pub mod cost {
    pub use r_engine_engine::cost::*;
    #[doc(hidden)]
    pub mod in_motion;
    pub use in_motion::*;
}
pub mod derived {
    pub(crate) use r_engine_engine::derived::in_base::MATERIAL_PHYSICAL_PROPERTIES;
    pub(crate) use r_engine_engine::derived::in_base::VariantNames;
    pub(crate) use r_engine_engine::derived::in_base::material_variant_physics;
}
pub mod dom {
    pub(crate) use r_engine_engine::dom::in_base::clear_map;
    pub(crate) use r_engine_engine::dom::*;
    pub(crate) use r_engine_engine::scene::dom::in_world;
}
pub(crate) use r_engine_engine::env_track;
pub(crate) use r_engine_engine::in_engine;
pub mod instance {
    pub(crate) use r_engine_engine::instance::*;
    pub(crate) use r_engine_engine::dispatch::instance::in_services::set_parent;
    pub(crate) use r_engine_engine::scene::instance::in_world::raw_set;
}
pub mod loopback {
    pub(crate) use r_engine_engine::loopback::bridge;
    pub mod replicate {
        #[doc(hidden)]
        pub mod in_motion;
        pub(crate) use crate::loopback::replicate::in_motion::in_order;
        pub(crate) use r_engine_engine::dom::in_base::InstanceId;
        pub(crate) use r_engine_engine::reflection::NameId;
        pub(crate) use r_engine_engine::in_engine::State;
        pub(crate) use r_engine_engine::loopback::replicate::in_engine::Change;
        pub(crate) use r_engine_engine::loopback::replicate::in_engine::Log;
        pub(crate) use r_engine_engine::loopback::replicate::in_engine::tell;
    }
    pub(crate) use r_engine_engine::loopback::bridge::Bridge;
    pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
    pub(crate) use r_engine_engine::dispatch::loopback::in_services::is_copy;
    pub(crate) use r_engine_engine::dispatch::loopback::lazy;
}
pub mod lua {
    pub(crate) use r_engine_engine::lua::*;
    pub mod convert {
        pub(crate) use r_engine_engine::runtime::lua::convert::in_script::to_lua;
        pub(crate) use r_engine_engine::lua::convert::*;
        pub(crate) use r_engine_engine::lua::convert::in_luacore::leading_number;
    }
    pub mod stubs { pub use r_engine_engine::dispatch::lua::stubs::in_services::resize_humanoid; }
    pub mod instance {
        pub(crate) use r_engine_engine::dispatch::lua::instance::in_services::set_parent;
        pub(crate) use r_engine_engine::scene::instance::in_world::set_property;
    }
    pub(crate) use r_engine_engine::lua::raw;
}
pub mod meshes_collision {
    pub(crate) use r_engine_engine::spatial::meshes_collision::in_physics::deferred_bounds;
}
pub(crate) use r_engine_engine::reflection;
pub(crate) use r_engine_engine::scheduler;
pub mod services {
    pub(crate) use r_engine_engine::dispatch::services::*;
    pub mod physics {
        pub(crate) use r_engine_engine::services::physics::in_engine::contact_masks;
    }
    pub(crate) use r_engine_engine::dispatch::services::players;
}
pub(crate) use r_engine_engine::signal;
pub(crate) use r_engine_engine::testing;
pub(crate) use r_engine_engine::value;
pub mod world {
    pub use r_engine_engine::scene::world::*;
    pub use r_engine_engine::spatial::world::broadphase;
    pub mod camera {
        pub(crate) use r_engine_engine::spatial::world::camera::in_physics::float_argument;
        pub(crate) use r_engine_engine::runtime::world::camera::in_script::cast_name;
        pub(crate) use r_engine_engine::scene::world::camera::*;
    }
    pub mod camera_moves {
        pub(crate) use r_engine_engine::spatial::world::camera::in_physics::int_argument;
    }
    pub use r_engine_engine::playback::world::character_sounds;
    pub mod gravity;
    pub mod humanoid;
    pub mod joints {
        pub(crate) use r_engine_engine::spatial::world::joints::*;
        pub(crate) use r_engine_engine::scene::world::joints::in_world;
        pub(crate) use r_engine_engine::spatial::world::joints::unread;
        pub(crate) use r_engine_engine::world::joints::in_engine::grid_root;
        pub(crate) use r_engine_engine::world::joints::in_engine::is_anchored;
        pub(crate) use r_engine_engine::world::joints::in_engine::mass_centre;
        pub(crate) use r_engine_engine::world::joints::in_engine::world_root;
        pub(crate) use r_engine_engine::scene::world::joints::in_world::solver_mass;
    }
    #[doc(hidden)]
    pub mod ownership;
    pub mod part_sensor;
    pub mod parts {
        pub(crate) use r_engine_engine::scene::world::parts::*;
        pub(crate) use r_engine_engine::spatial::world::parts::in_physics::object_argument;
        pub(crate) use r_engine_engine::dispatch::world::parts::in_services::break_joints;
        pub(crate) use r_engine_engine::dispatch::world::parts::in_services::break_model_joints;
    }
    pub mod physics {
        pub use r_engine_engine::world::physics::*;
        pub mod body {
            pub(crate) use r_engine_engine::world::physics::body::in_engine;
            pub(crate) use r_engine_solver::world::physics::body::*;
        }
        pub mod constraints {
            pub(crate) use crate::bindings::world::physics::constraints::*;
            pub(crate) use r_engine_engine::scene::world::physics::constraints::distance::in_world::reel;
        }
        pub mod controllers;
        pub mod events;
        pub mod fallen {
            pub use r_engine_engine::world::physics::fallen::*;
            #[doc(hidden)]
            pub mod in_motion;
            pub(crate) use crate::world::physics::fallen::in_motion::below_height;
            pub(crate) use crate::world::physics::fallen::in_motion::remove_fallen;
            pub(crate) use r_engine_engine::dom::in_base::InstanceId;
            pub(crate) use r_engine_engine::in_engine::Engine;
            pub(crate) use r_engine_solver::world::physics::body::Bodies;
        }
        pub mod humanoid;
        #[doc(hidden)]
        pub mod in_motion;
        pub(crate) use r_engine_engine::spatial::world::physics::in_physics;
        pub(crate) use crate::movement::world::physics::in_services;
        pub mod movers {
            pub use r_engine_engine::world::physics::movers::*;
            #[doc(hidden)]
            pub mod in_motion;
            pub mod registry {
                pub use r_engine_engine::world::physics::movers::registry::*;
                #[doc(hidden)]
                pub mod in_motion;
                pub(crate) use crate::world::physics::movers::registry::in_motion::install;
                pub(crate) use r_engine_engine::world::physics::movers::Drive;
                pub(crate) use r_engine_engine::world::physics::movers::activity::Activity;
                pub(crate) use r_engine_kinds::world::physics::movers::in_kinds::Kind;
                pub(crate) use r_engine_kinds::world::physics::movers::properties::Keys;
            }
            pub(crate) use crate::world::physics::movers::in_motion::install;
            pub(crate) use crate::world::physics::rows;
            pub(crate) use r_engine_engine::world::physics::movers::registry::Movers;
            pub(crate) use r_engine_kinds::world::physics::movers::in_kinds::Kind;
        }
        pub mod rows {
            pub(crate) use r_engine_engine::world::physics::rows::in_engine::Source;
            pub(crate) use r_engine_engine::world::physics::rows::in_engine::Sources;
            pub(crate) use r_engine_engine::world::physics::rows::in_engine::Step;
            pub(crate) use r_engine_engine::world::physics::rows::in_engine::register;
            pub(crate) use r_engine_engine::world::physics::rows::in_engine::wake;
            pub(crate) use r_engine_solver::world::physics::rows::*;
        }
        pub mod skateboard {
            pub(crate) use r_engine_engine::world::physics::skateboard::in_engine;
            pub(crate) use r_engine_kinds::world::physics::skateboard::in_kinds::Names;
            pub(crate) use r_engine_solver::world::physics::skateboard::*;
        }
        pub mod sleep {
            pub(crate) use r_engine_kinds::world::physics::sleep::in_kinds::LINEAR;
        }
        pub mod summaries;
        pub mod terrain {
            pub use r_engine_engine::world::physics::terrain::*;
            #[doc(hidden)]
            pub mod in_motion;
            pub(crate) use crate::world::physics::rows;
            pub(crate) use r_engine_engine::dom::in_base::InstanceId;
            pub(crate) use r_engine_engine::reflection::EnumItemId;
            pub(crate) use r_engine_engine::world::physics::Physics;
            pub(crate) use r_engine_kinds::world::terrain::Voxels;
            pub(crate) use r_engine_solver::world::physics::body::BodyId;
            pub(crate) use r_engine_engine::scene::world::physics::terrain::in_world;
        }
        pub(crate) use crate::world::gravity;
        pub(crate) use crate::world::joints;
        pub(crate) use crate::world::physics::in_motion::collision_filter;
        pub(crate) use crate::world::physics::in_motion::group_index;
        pub(crate) use crate::world::query;
        pub(crate) use r_engine_engine::dom::in_base::InstanceId;
        pub(crate) use r_engine_engine::reflection::NameId;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::in_engine::State;
        pub(crate) use r_engine_engine::world::physics::broad::Broad;
        pub(crate) use r_engine_engine::world::physics::sleep::Sleep;
        pub(crate) use r_engine_kinds::world::physics::in_kinds::Parts;
        pub(crate) use r_engine_kinds::world::physics::in_kinds::box_speed_cut;
        pub(crate) use r_engine_kinds::world::physics::in_kinds::box_stride;
        pub(crate) use r_engine_kinds::world::physics::in_kinds::motion_input;
        pub(crate) use r_engine_engine::spatial::world::physics::in_physics::solver_colliders;
        pub(crate) use r_engine_solver::world::physics::body::Bodies;
        pub(crate) use r_engine_solver::world::physics::contact::Contacts;
        pub(crate) use r_engine_solver::world::physics::in_solver::cube_stride;
        pub(crate) use r_engine_solver::world::physics::in_solver::swept_box_stride;
        pub(crate) use r_engine_solver::world::physics::island::Islands;
        pub(crate) use r_engine_solver::world::physics::solver::Solver;
    }
    pub mod query {
        pub(crate) use r_engine_kinds::world::query::in_kinds::ShapeNames;
        pub(crate) use r_engine_engine::spatial::world::query::*;
    }
    pub mod terrain {
        pub(crate) use r_engine_kinds::world::terrain::*;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::crater;
    }
    pub mod terrain_surface {
        pub(crate) use r_engine_engine::spatial::world::terrain_surface::*;
        pub(crate) use r_engine_engine::scene::world::terrain_surface::in_world::centre;
        pub(crate) use r_engine_engine::scene::world::terrain_surface::in_world::faces;
    }
    pub(crate) use r_engine_engine::members::world::in_anim::cframe_view;
    pub use r_engine_engine::world::in_engine::world_root_of;
}
pub(crate) use r_engine_engine::dom::in_base::InstanceId;
pub(crate) use r_engine_engine::reflection::ClassId;
pub(crate) use r_engine_engine::reflection::K;
pub(crate) use r_engine_engine::reflection::NameId;
pub(crate) use r_engine_engine::reflection::Reflection;
pub(crate) use r_engine_engine::value::Value;
pub(crate) use r_engine_engine::in_engine::Engine;
pub(crate) use r_engine_engine::in_engine::Hooks;
pub(crate) use r_engine_engine::in_engine::State;

#[doc(hidden)]
#[path = "motion_bindings.rs"]
pub mod bindings;

#[doc(hidden)]
#[path = "motion_movement.rs"]
pub mod movement;
