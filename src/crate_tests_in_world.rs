//! Geometry, collision and constraint tests that need just the solver.
#![cfg(test)]

/// Turns `r_engine_support::testing` on before `main`. It stands in this program's own code, so no linker leaves it out
/// (tests/mode finds a test crate that lacks these lines).
#[used]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
static TESTS_ARE_ON: extern "C" fn() = r_engine_test_mode::start;

#[test]
fn the_switch_of_the_tests_is_on() {
    assert!(r_engine_support::testing::on(), "checks only tests make are silent in this program");
}

use r_engine_support::{env_track, ids::InstanceId};

mod world {
    mod gravity {
        pub(crate) use r_engine_solver::world::gravity::in_solver::Body;
    }
    mod grid {
        use glam::{Affine3A, Vec3};
        use r_engine_solver::world::grid::*;
        mod tests;
    }
    mod convex {
        use glam::{DVec3, Vec3};
        pub(crate) use r_engine_solver::world::convex::*;
        mod tests;
    }

    mod physics {
        mod body {
            use glam::{Mat3, Quat, Vec3};
            use crate::{InstanceId, world::gravity::Body};
            pub(crate) use r_engine_solver::world::physics::body::*;
            use super::{collide::{Pose, Shape}, contact::Material};
            mod tests;
        }
        mod collide {
            use std::sync::Arc;
            pub(crate) use r_engine_solver::world::physics::collide::*;
            mod reference;
            mod differential;
            mod tests;
            mod sphere {
                use super::{Manifold, Pose};
                use glam::Vec3;
                use r_engine_solver::world::physics::collide::sphere::ball_box;
                mod tests;
            }
        }
        mod constraints {
            mod pivot_pairs {
                use r_engine_solver::world::physics::constraints::pivot_pairs::PivotPairs;
                use crate::InstanceId;
                mod tests;
            }
        }
        mod contact {
            use super::collide::{Manifold, Pose};
            use glam::Vec3;
            pub(crate) use r_engine_solver::world::physics::contact::*;
            mod tests;
        }
        mod ldl {
            use glam::Quat;
            use r_engine_solver::world::physics::{ldl::*, solver::ExternalEquation};
            mod tests;
        }
        mod parallel {
            use std::panic::{AssertUnwindSafe, catch_unwind};
            use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
            use std::time::Instant;
            use r_engine_solver::world::physics::parallel::*;
            mod tests;
        }
        mod rows {
            pub(crate) use r_engine_solver::world::physics::rows::*;
            mod clock_tests;
        }
        mod stiffness {
            use glam::{Mat3, Vec3};
            use r_engine_solver::world::physics::{body::Bodies, in_solver::Substep, rows::Row, stiffness::*};
            mod tests;
        }
    }
}
