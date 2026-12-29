//! The crate r-engine-solver, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

use r_engine_support::ids::InstanceId;
use r_engine_support::{env_track, testing};

mod reflection {
    pub(crate) use r_engine_support::ids::EnumItemId;
}

pub mod world {
    pub mod convex;
    pub mod gravity {
        #[doc(hidden)]
        pub mod in_solver;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_solver::Body;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_solver::FlightDrift;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_solver::LocalMass;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_solver::Motion;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_solver::finite_inverse_inertia;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_solver::gravity_delta;
    }
    pub mod grid;
    pub mod physics {
        pub mod body;
        pub mod broad {
            #[doc(hidden)]
            pub mod in_solver;
            #[allow(unused_imports)] pub(crate) use crate::world::physics::body::Bodies;
            #[allow(unused_imports)] pub(crate) use crate::world::physics::body::BodyId;
            #[allow(unused_imports)] pub(crate) use crate::world::physics::body::Collider;
            #[allow(unused_imports)] pub(crate) use crate::world::physics::body::FloorGeometry;
            #[allow(unused_imports)] pub(crate) use crate::world::physics::broad::in_solver::Pair;
        }
        pub mod collide;
        pub mod constraints {
            pub mod animation {
                #[doc(hidden)]
                pub mod in_solver;
            }
            pub mod articulated {
                #[doc(hidden)]
                pub mod in_solver;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::collide::Pose;
                pub(crate) use crate::InstanceId;
            }
            pub mod cylindrical {
                #[doc(hidden)]
                pub mod in_solver;
            }
            pub mod distance {
                #[doc(hidden)]
                pub mod in_solver;
            }
            pub mod drive {
                #[doc(hidden)]
                pub mod in_solver;
            }
            pub mod geometry {
                #[doc(hidden)]
                pub mod in_solver;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::collide::Pose;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::rows::Row;
            }
            pub mod inputs {
                #[doc(hidden)]
                pub mod in_solver;
                pub(crate) use r_engine_support::ids::NameId;
            }
            pub mod pivot_pairs;
            pub mod torsion {
                #[doc(hidden)]
                pub mod in_solver;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::constraints::geometry::in_solver::cross_axis;
            }
        }
        pub mod contact;
        pub mod endpoint;
        #[doc(hidden)]
        pub mod in_solver;
        pub mod island;
        pub mod ldl;
        pub mod parallel;
        #[doc(hidden)]
        pub mod rate;
        pub mod rows;
        pub mod skateboard;
        pub mod sleep {
            #[doc(hidden)]
            pub mod in_solver;
            #[allow(unused_imports)] pub(crate) use crate::world::physics::sleep::in_solver::Rest;
        }
        pub mod solver;
        pub mod stiffness;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity;
        #[allow(unused_imports)] pub(crate) use crate::world::physics::body::Bodies;
        #[allow(unused_imports)] pub(crate) use crate::world::physics::in_solver::FlightShape;
        #[allow(unused_imports)] pub(crate) use crate::world::physics::in_solver::Substep;
    }
}
