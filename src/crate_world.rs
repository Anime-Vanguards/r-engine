//! The crate r-engine-world, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};

pub mod cost {
    pub(crate) use r_engine_engine::cost::*;
    pub(crate) use r_engine_engine::scene::cost::in_world;
    pub(crate) use in_world::*;
}
pub mod instance {
    pub(crate) use r_engine_engine::instance::*;
    pub(crate) use r_engine_engine::scene::instance::in_world;
    pub(crate) use crate::instance::in_world::raw_set;
}
pub(crate) use r_engine_engine::lua;
pub(crate) use r_engine_engine::reflection;
pub(crate) use r_engine_engine::scheduler;
pub mod services {
    pub(crate) use r_engine_engine::services::in_engine::Behaviors;
    pub(crate) use r_engine_engine::services::in_engine::MethodFn;
}
pub(crate) use r_engine_engine::value;
pub mod world {
    pub use r_engine_engine::scene::world::*;
    pub use r_engine_kinds::world::aero;
    #[doc(hidden)]
    pub use r_engine_engine::spatial::world::box_cast;
    pub use r_engine_engine::spatial::world::broadphase;
    pub use r_engine_engine::scene::world::camera;
    #[doc(hidden)]
    pub mod character_mood {
        pub use r_engine_engine::world::character_mood::in_engine;
        pub use r_engine_kinds::world::character_mood::in_kinds;
        #[doc(hidden)]
        pub use r_engine_engine::scene::world::character_mood::in_world;
    }
    #[doc(hidden)]
    pub mod default_listener {
        pub use r_engine_kinds::world::default_listener::in_kinds;
        #[doc(hidden)]
        pub use r_engine_engine::scene::world::default_listener::in_world;
    }
    #[doc(hidden)]
    pub mod character_sounds {
        pub use r_engine_engine::world::character_sounds::in_engine;
        pub use r_engine_kinds::world::character_sounds::in_kinds;
    }
    #[doc(hidden)]
    pub mod convex {
        pub use r_engine_solver::world::convex::*;
        pub use r_engine_kinds::world::convex::in_kinds;
        pub use r_engine_kinds::world::convex::in_kinds::sweep_sphere_triangle;
    }
    #[doc(hidden)]
    pub use r_engine_engine::scene::world::camera_fov;
    #[doc(hidden)]
    pub mod camera_moves;
    #[doc(hidden)]
    pub use r_engine_engine::scene::world::camera_state;
    #[doc(hidden)]
    pub use r_engine_engine::scene::world::faces;
    pub use r_engine_engine::scene::world::frame;
    pub mod gravity {
        #[doc(hidden)]
        pub use r_engine_kinds::world::gravity::compound;
        #[doc(hidden)]
        pub use r_engine_engine::world::gravity::in_engine;
        #[doc(hidden)]
        pub use r_engine_kinds::world::gravity::in_kinds;
        #[doc(hidden)]
        pub use r_engine_engine::spatial::world::gravity::in_physics;
        #[doc(hidden)]
        pub use r_engine_solver::world::gravity::in_solver;
        #[doc(hidden)]
        pub use r_engine_engine::scene::world::gravity::in_world;
    }
    pub use r_engine_solver::world::grid;
    pub mod humanoid {
        #[doc(hidden)]
        pub use r_engine_engine::world::humanoid::in_engine;
        #[doc(hidden)]
        pub use r_engine_kinds::world::humanoid::in_kinds;
    }
    pub mod interact {
        #[doc(hidden)]
        pub use r_engine_kinds::world::interact::in_kinds;
    }
    pub mod joints {
        pub use r_engine_engine::spatial::world::joints::*;
        #[doc(hidden)]
        pub use r_engine_engine::scene::world::joints::in_world;
        #[doc(hidden)]
        pub mod listed {
            pub use r_engine_engine::world::joints::listed::*;
            pub use r_engine_engine::spatial::world::joints::listed::in_physics;
        }
        #[doc(hidden)]
        pub use r_engine_engine::spatial::world::joints::unread;
        pub use crate::world::joints::in_world::{property_changed, reparented, move_alone};
    }
    #[doc(hidden)]
    pub use r_engine_engine::scene::world::lift;
    #[doc(hidden)]
    pub use r_engine_engine::spatial::world::round;
    #[doc(hidden)]
    pub use r_engine_engine::scene::world::model_bounds;
    pub use r_engine_engine::scene::world::mouse;
    #[doc(hidden)]
    pub mod navigation {
        pub use r_engine_kinds::world::navigation::in_kinds;
    }
    #[doc(hidden)]
    pub mod ownership {
        pub use r_engine_engine::world::ownership::in_engine;
        pub use r_engine_kinds::world::ownership::in_kinds;
    }
    #[doc(hidden)]
    pub use r_engine_engine::scene::world::parts;
    pub mod physics {
        pub use r_engine_engine::world::physics::*;
        #[doc(hidden)]
        pub mod body {
            pub use r_engine_solver::world::physics::body::*;
            pub use r_engine_engine::world::physics::body::in_engine;
            pub use r_engine_engine::world::physics::body::in_engine::{MeshFloorInEngine, BodiesInEngine};
        }
        #[doc(hidden)]
        pub mod constraints {
            pub use r_engine_engine::world::physics::constraints::animation;
            pub mod articulated {
                pub use r_engine_engine::world::physics::constraints::articulated::*;
                #[doc(hidden)]
                pub use r_engine_engine::scene::world::physics::constraints::articulated::in_world;
            }
            pub use r_engine_engine::world::physics::constraints::ball_socket;
            pub use r_engine_engine::world::physics::constraints::cylindrical;
            pub mod distance {
                pub use r_engine_engine::world::physics::constraints::distance::*;
                #[doc(hidden)]
                pub use r_engine_engine::scene::world::physics::constraints::distance::in_world;
            }
            pub use r_engine_engine::world::physics::constraints::drive;
            pub use r_engine_engine::world::physics::constraints::geometry;
            pub use r_engine_engine::world::physics::constraints::hinge;
            pub use r_engine_engine::world::physics::constraints::inputs;
            pub use r_engine_solver::world::physics::constraints::pivot_pairs;
            pub use r_engine_engine::world::physics::constraints::prismatic;
            pub use r_engine_engine::world::physics::constraints::torsion;
            pub use r_engine_engine::world::physics::constraints::universal;
        }
        #[doc(hidden)]
        pub mod controllers {
            pub use r_engine_engine::world::physics::controllers::in_engine;
            pub use r_engine_kinds::world::physics::controllers::in_kinds;
        }
        #[doc(hidden)]
        pub mod endpoint {
            pub use r_engine_solver::world::physics::endpoint::*;
            pub use r_engine_engine::world::physics::endpoint::in_engine;
        }
        #[doc(hidden)]
        pub mod events {
            pub use r_engine_engine::world::physics::events::in_engine;
            pub use r_engine_kinds::world::physics::events::in_kinds;
            pub use r_engine_engine::spatial::world::physics::events::in_physics;
            pub mod reports {
                pub use r_engine_engine::world::physics::events::reports::in_engine;
                pub use r_engine_kinds::world::physics::events::reports::in_kinds;
            }
        }
        #[doc(hidden)]
        pub mod humanoid {
            pub use r_engine_engine::world::physics::humanoid::activity;
            pub mod climb {
                pub use r_engine_kinds::world::physics::humanoid::climb::in_kinds;
            }
            pub mod floor {
                pub use r_engine_engine::world::physics::humanoid::floor::in_engine;
                pub use r_engine_kinds::world::physics::humanoid::floor::in_kinds;
            }
            pub use r_engine_engine::world::physics::humanoid::in_engine;
            pub use r_engine_kinds::world::physics::humanoid::in_kinds;
            pub use r_engine_kinds::world::physics::humanoid::motion;
            pub mod scale {
                pub use r_engine_kinds::world::physics::humanoid::scale::in_kinds;
            }
            pub mod seat {
                pub use r_engine_kinds::world::physics::humanoid::seat::in_kinds;
            }
            pub use r_engine_kinds::world::physics::humanoid::steady;
            pub use r_engine_engine::world::physics::humanoid::translation;
            pub mod walk {
                pub use r_engine_engine::world::physics::humanoid::walk::flight;
                pub use r_engine_engine::world::physics::humanoid::walk::in_engine;
                pub use r_engine_kinds::world::physics::humanoid::walk::in_kinds;
                pub mod mixed {
                    pub use r_engine_engine::world::physics::humanoid::walk::mixed::in_engine;
                    pub use r_engine_kinds::world::physics::humanoid::walk::mixed::in_kinds;
                }
                pub use r_engine_engine::world::physics::humanoid::walk::slice;
                pub use r_engine_kinds::world::physics::humanoid::walk::tick;
            }
        }
        #[doc(hidden)]
        pub use r_engine_engine::spatial::world::physics::in_physics;
        pub mod rows {
            pub use r_engine_solver::world::physics::rows::*;
            #[doc(hidden)]
            pub use r_engine_engine::world::physics::rows::in_engine;
            pub use r_engine_engine::world::physics::rows::in_engine::{Step, Source, register, retain_endpoint, retained_parts_at_root, release_endpoint, wake};
            #[doc(hidden)]
            pub use r_engine_engine::world::physics::rows::in_engine::Sources;
        }
        #[doc(hidden)]
        pub mod skateboard {
            pub use r_engine_solver::world::physics::skateboard::*;
            pub use r_engine_engine::world::physics::skateboard::in_engine;
            pub use r_engine_kinds::world::physics::skateboard::in_kinds;
            pub use r_engine_kinds::world::physics::skateboard::in_kinds::Names;
            pub use r_engine_engine::world::physics::skateboard::in_engine::BoardInEngine;
        }
        #[doc(hidden)]
        pub mod summaries {
            pub use r_engine_engine::world::physics::summaries::in_engine;
            pub use r_engine_kinds::world::physics::summaries::in_kinds;
        }
        #[doc(hidden)]
        pub mod terrain {
            pub use r_engine_engine::world::physics::terrain::*;
            #[doc(hidden)]
            pub use r_engine_engine::scene::world::physics::terrain::in_world;
            pub use crate::world::physics::terrain::in_world::GroundInWorld;
        }
    }
    pub use r_engine_engine::spatial::world::query;
    pub mod sound {
        #[doc(hidden)]
        pub use r_engine_engine::world::sound::in_engine;
        #[doc(hidden)]
        pub use r_engine_kinds::world::sound::in_kinds;
    }
    #[doc(hidden)]
    pub use r_engine_engine::scene::world::sound_rules;
    pub mod terrain {
        pub use r_engine_kinds::world::terrain::*;
        #[doc(hidden)]
        pub use r_engine_engine::spatial::world::terrain::in_physics;
        #[doc(hidden)]
        pub use r_engine_engine::spatial::world::terrain::in_physics::MATERIALS;
    }
    #[doc(hidden)]
    pub use r_engine_engine::scene::world::terrain_saved;
    #[doc(hidden)]
    pub mod terrain_cells;
    #[doc(hidden)]
    pub mod terrain_colors;
    #[doc(hidden)]
    pub mod terrain_surface {
        pub use r_engine_engine::spatial::world::terrain_surface::*;
        #[doc(hidden)]
        pub use r_engine_engine::scene::world::terrain_surface::in_world;
        pub use crate::world::terrain_surface::in_world::{centre, faces};
    }
    pub mod wireframe {
        pub use r_engine_kinds::world::wireframe::*;
        #[doc(hidden)]
        pub use r_engine_engine::scene::world::wireframe::in_world;
        pub use crate::world::wireframe::in_world::encoded;
    }
}
pub(crate) use r_engine_engine::dom::in_base::InstanceId;
pub(crate) use r_engine_engine::reflection::ClassId;
pub(crate) use r_engine_engine::reflection::NameId;
pub(crate) use r_engine_engine::reflection::Reflection;
pub(crate) use r_engine_engine::in_engine::Engine;
pub(crate) use r_engine_engine::in_engine::State;

#[doc(hidden)]
#[path = "world_geometry.rs"]
pub mod geometry;

#[doc(hidden)]
#[path = "world_views.rs"]
pub mod views;
