//! Physics callbacks used by the motion step.

pub mod meshes_collision {
    pub(crate) use r_engine_engine::spatial::meshes_collision::ray;
}
pub mod world {
    pub use r_engine_engine::scene::world::*;
    pub use r_engine_solver::world::convex;
    pub mod humanoid {
        pub(crate) use r_engine_engine::dispatch::world::humanoid::in_services;
    }
    pub mod joints {
        pub(crate) use r_engine_engine::spatial::world::joints::*;
        pub(crate) use r_engine_engine::world::joints::in_engine::grid_root;
        pub(crate) use r_engine_engine::world::joints::in_engine::link_count;
    }
    pub mod ownership {
        pub(crate) use r_engine_engine::dispatch::world::ownership::in_services;
        pub(crate) use crate::movement::world::ownership::in_services::remote;
    }
    pub mod physics {
        pub use r_engine_engine::world::physics::*;
        pub use r_engine_solver::world::physics::body;
        pub mod humanoid {
            pub(crate) use r_engine_engine::world::physics::humanoid::activity;
            #[doc(hidden)]
            pub mod climb;
            #[doc(hidden)]
            pub mod floor;
            #[doc(hidden)]
            pub mod in_services;
            pub mod motion {
                pub use r_engine_kinds::world::physics::humanoid::motion::*;
                #[doc(hidden)]
                pub mod in_services;
            }
            pub mod steady {
                pub use r_engine_kinds::world::physics::humanoid::steady::*;
                #[doc(hidden)]
                pub mod in_services;
                pub(crate) use r_engine_solver::world::physics::body::Bodies;
            }
            pub mod translation {
                pub use r_engine_engine::world::physics::humanoid::translation::*;
                #[doc(hidden)]
                pub mod in_services;
                pub(crate) use r_engine_engine::world::physics::humanoid::in_engine::Rig;
                pub(crate) use r_engine_engine::world::physics::rows::in_engine::Step;
            }
            pub mod walk {
                #[doc(hidden)]
                pub mod in_services;
                pub mod mixed {
                    pub(crate) use r_engine_engine::world::physics::humanoid::walk::mixed::in_engine::Mixed;
                }
                pub mod slice {
                    pub use r_engine_engine::world::physics::humanoid::walk::slice::*;
                    #[doc(hidden)]
                    pub mod in_services;
                    pub(crate) use r_engine_engine::world::physics::humanoid::in_engine::Rig;
                    pub(crate) use r_engine_kinds::world::physics::humanoid::walk::slice::in_kinds::Lane;
                    pub(crate) use r_engine_kinds::world::physics::in_kinds::Frame;
                    pub(crate) use r_engine_solver::world::physics::body::Bodies;
                    pub(crate) use r_engine_solver::world::physics::broad::in_solver::Bounds;
                    pub(crate) use r_engine_solver::world::physics::collide::Pose;
                }
                pub(crate) use crate::movement::world::physics::humanoid::floor;
                pub(crate) use crate::movement::world::physics::humanoid::motion::in_services::REST_SPEED;
                pub(crate) use crate::movement::world::physics::humanoid::walk::in_services::eligible_body;
                pub(crate) use crate::movement::world::physics::humanoid::walk::in_services::sensor_radius;
                pub(crate) use r_engine_engine::world::physics::humanoid::in_engine::Rig;
                pub(crate) use r_engine_engine::world::physics::humanoid::walk::in_engine::Runner;
                pub(crate) use r_engine_kinds::world::humanoid::in_kinds::RUNNING;
                pub(crate) use r_engine_kinds::world::physics::humanoid::walk::in_kinds::tiles;
                pub(crate) use r_engine_solver::world::physics::body::Bodies;
                pub(crate) use r_engine_solver::world::physics::body::BodyId;
                pub(crate) use r_engine_solver::world::physics::collide::Pose;
            }
            pub(crate) use crate::movement::world::humanoid::in_services::DEAD;
            pub(crate) use crate::movement::world::humanoid::in_services::FREEFALL;
            pub(crate) use crate::movement::world::humanoid::in_services::LANDED;
            pub(crate) use crate::movement::world::physics::humanoid::floor::Footprint;
            pub(crate) use r_engine_engine::dom::in_base::InstanceId;
            pub(crate) use r_engine_engine::world::humanoid::in_engine::SWIMMING;
            pub(crate) use r_engine_engine::world::physics::humanoid::in_engine::Rig;
            pub(crate) use r_engine_engine::world::physics::rows::in_engine::Step;
            pub(crate) use r_engine_kinds::world::humanoid::in_kinds::CLIMBING;
            pub(crate) use r_engine_kinds::world::humanoid::in_kinds::JUMPING;
            pub(crate) use r_engine_kinds::world::humanoid::in_kinds::RUNNING;
            pub(crate) use r_engine_kinds::world::physics::humanoid::in_kinds::Drive;
            pub(crate) use r_engine_kinds::world::physics::humanoid::in_kinds::Feedback;
            pub(crate) use r_engine_kinds::world::physics::humanoid::in_kinds::WalkInput;
            pub(crate) use r_engine_solver::world::physics::body::BodyId;
            pub(crate) use r_engine_solver::world::physics::collide::Pose;
        }
        #[doc(hidden)]
        pub mod in_services;
        pub mod rows {
            pub(crate) use r_engine_engine::world::physics::rows::in_engine::Step;
            pub(crate) use r_engine_solver::world::physics::rows::*;
        }
        pub(crate) use crate::movement::world::joints;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::in_engine::State;
    }
    pub use r_engine_engine::spatial::world::query;
    pub use r_engine_engine::world::in_engine::world_root_of;
}
pub(crate) use r_engine_engine::dom::in_base::InstanceId;
pub(crate) use r_engine_engine::in_engine::State;
