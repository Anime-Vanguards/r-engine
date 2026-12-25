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

pub use r_engine::*;
pub use r_engine_test_help::{test_harness, test_script, test_temp};
pub mod world {
    pub use ::mlua::prelude::Lua;
    pub use ::rbx_dom_weak::types::Variant;
    pub use r_engine::InstanceId;
    pub use r_engine::State;
    pub use r_engine::derived;
    pub use r_engine::value::Value;
    pub use r_engine::world::*;
    pub(crate) mod model_bounds_tests;
    pub(crate) mod tests;
    pub mod character_mood {
        pub use r_engine::world::character_mood::*;
        pub(crate) mod tests;
    }
    pub mod character_sounds {
        pub use r_engine::world::character_sounds::*;
        pub(crate) mod tests;
    }
    pub mod parts {
        pub use r_engine::world::parts::*;
        pub(crate) mod tests;
    }
    pub mod physics {
        pub use r_engine::world::physics::*;
        pub mod collide {
            pub use ::std::sync::Arc;
            pub use r_engine::world::physics::collide::*;
            pub(crate) mod reference;
            pub(crate) mod differential;
            pub(crate) mod tests;
        }
        pub mod constraints {
            pub use r_engine::world;
            pub use r_engine::world::physics::constraints::*;
            pub(crate) mod distance_tests;
            pub(crate) mod tests;
        }
        pub mod movers {
            pub use r_engine::world::physics::movers::*;
            pub(crate) mod tests;
        }
    }
    pub mod sound {
        pub use r_engine::world::sound::*;
        pub(crate) mod tests;
    }
}
pub mod sort {
    pub use r_engine::sort::*;
    pub use r_engine::sort::order::by;
}
pub mod player_scripts {
    pub use r_engine::player_scripts::*;
    pub use r_engine_test_help::player_scripts::tests;
}
