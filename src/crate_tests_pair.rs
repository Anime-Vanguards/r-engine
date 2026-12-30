//! Tests of r-engine that need nothing but its library, as a crate of their own (split.json).
#![cfg(test)]
#![allow(unused_imports)]

/// Turns `r_engine::testing` on before `main`. It stands in this program's own code, so no linker leaves it out
/// (tests/mode finds a test crate that lacks these lines).
#[used]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
static TESTS_ARE_ON: extern "C" fn() = r_engine_test_mode::start;

#[test]
fn the_switch_of_the_tests_is_on() {
    assert!(r_engine::testing::on(), "checks only tests make are silent in this program");
}

pub use ::std::path::PathBuf;
pub use ::std::sync::Arc;
pub use r_engine::*;
pub(crate) mod library_api_tests;
pub(crate) mod server_tests;
pub(crate) mod client_profile_script_tests;
pub(crate) mod request_tests;
pub(crate) mod loopback_tests;
pub(crate) mod player_scripts_tests;
pub(crate) mod loopback_session_tests;
pub(crate) mod loopback_camera_tests;
pub(crate) mod loopback_touch_tests;
pub(crate) mod teams_tests;
pub(crate) mod unemulated_tests;
pub(crate) mod luau_profile_tests;
pub(crate) mod profiler_tests;
pub(crate) mod profiler_prices_tests;
pub(crate) mod profiler_vm_tests;
pub use r_engine_test_help::{test_harness, test_script, test_temp, test_wait};
mod loopback_character_tests;
pub mod player_scripts {
    pub use r_engine::player_scripts::*;
    pub mod tests {
pub use r_engine_test_help::player_scripts::tests::*;
    }
}
pub mod client_profile {
    pub use r_engine::client_profile::*;
    pub(crate) mod tests;
}
pub mod meshes_collision {
    pub use ::glam::Mat3;
    pub use ::glam::Vec3;
    pub use ::std::rc::Rc;
    pub use ::std::rc::Weak;
    pub use ::std::sync::Arc;
    pub use r_engine::Engine;
    pub use r_engine::dom::InstanceId;
    pub use r_engine::meshes_collision::*;
    pub use r_engine::meshes_collision::created::Created;
    pub use r_engine::meshes_collision::created::Fidelity;
    pub use r_engine::world::physics::collide::Shape;
    pub(crate) mod tests;
}
pub mod services {
    pub use r_engine::services::*;
    pub(crate) mod starting_tests;
}
pub mod world {
    pub use r_engine::world::*;
    pub mod default_listener {
        pub use r_engine::world::default_listener::*;
        pub(crate) mod tests;
    }
    pub mod physics {
        pub use r_engine::world::physics::*;
        pub mod collide {
            pub use r_engine::world::physics::collide::*;
            pub use r_engine::world::physics::collide::proximity::proximity;
        }
    }
}
pub mod sort {
    pub use r_engine::sort::*;
    pub use r_engine::sort::order::by;
}
