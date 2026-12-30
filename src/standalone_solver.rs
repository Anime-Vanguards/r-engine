//! Run the solver's geometry, contact and clock tests without building the virtual machine.

#![cfg(test)]

mod world {
    mod convex {
        use glam::{DVec3, Vec3};
        use r_engine_solver::world::convex::*;
        mod tests;
    }

    mod physics {
        mod collide {
            use std::sync::Arc;
            pub(super) use r_engine_solver::world::physics::collide::*;
            mod tests;

            pub(super) mod sphere {
                use super::{Manifold, Pose};
                use glam::Vec3;
                use r_engine_solver::world::physics::collide::sphere::ball_box;
                mod tests;
            }
        }

        mod constraints {
            mod pivot_pairs {
                use r_engine_solver::world::physics::constraints::pivot_pairs::PivotPairs;
                use r_engine_support::ids::InstanceId;
                mod tests;
            }
        }

        mod contact {
            use super::collide::{Manifold, Pose};
            use glam::Vec3;
            use r_engine_solver::world::physics::contact::*;
            mod tests;
        }

        mod rows {
            use r_engine_solver::world::physics::rows::*;
            mod clock_tests;
        }
    }
}
