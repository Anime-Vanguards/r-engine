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

pub use ::std::path::Path;
pub use ::std::path::PathBuf;
pub use ::std::rc::Rc;
pub use r_engine::*;
pub(crate) mod tests;
pub(crate) mod dom_migration_tests;
pub(crate) mod path2d_tests;
pub(crate) mod scheduler_tests;
pub(crate) mod advance_tests;
pub(crate) mod write_price_tests;
pub(crate) mod engine_function_tests;
pub(crate) mod documented_tests;
pub(crate) mod client_rules_tests;
pub(crate) mod service_rules_tests;
pub(crate) mod engine_thread_tests;
pub(crate) mod layer_tests;
pub(crate) mod script_env_tests;
pub(crate) mod script_start_tests;
pub use ::std::cell::Cell;
pub use ::std::sync::Arc;
pub use r_engine_test_help::{test_harness, test_script, test_temp};
pub mod lua {
    pub use r_engine::lua::*;
    pub(crate) mod datatype_tests;
    pub(crate) mod realm_tests;
    pub(crate) mod volume_tests;
}
pub mod services {
    pub use r_engine::services::*;
    pub(crate) mod core_settings_tests;
    pub(crate) mod context_actions_tests;
    pub(crate) mod pathfinding_tests;
    pub(crate) mod text_filter_tests;
    pub(crate) mod video_frame_tests;
    pub mod audio {
        pub use r_engine::services::audio::*;
        pub(crate) mod tests;
    }
    pub mod localization {
        pub use r_engine::services::localization::*;
        pub(crate) mod tests;
    }
}
pub mod sort {
    pub use r_engine::sort::*;
    pub use r_engine::sort::order::by;
}
