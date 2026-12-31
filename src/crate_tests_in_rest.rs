//! Tests of project data and the VM that need no engine session.
#![cfg(test)]

/// Turns `r_engine_vm::testing` on before `main`. It stands in this program's own code, so no linker leaves it out
/// (tests/mode finds a test crate that lacks these lines).
#[used]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
static TESTS_ARE_ON: extern "C" fn() = r_engine_test_mode::start;

#[test]
fn the_switch_of_the_tests_is_on() {
    assert!(r_engine_vm::testing::on(), "checks only tests make are silent in this program");
}

use r_engine_base::ids::InstanceId;
use r_engine_vm::reflection;
mod test_temp;
mod test_temp_tests;

mod client_profile {
    use r_engine_project::client_profile::*;
    mod tests;
}

mod project {
    pub(crate) use r_engine_project::project::*;
    mod data_files {
        use r_engine_project::project::data_files::*;
        mod tests;
    }
    mod ignore_paths {
        use ::std::path::Path;
        use ::std::sync::Arc;
        use r_engine_project::project::ignore_paths::*;
        mod tests;
    }
    mod localization_csv {
        use r_engine_project::project::localization_csv::*;
        mod tests;
    }
}
mod cost {
    use r_engine_vm::cost::*;
    use r_engine_vm::reflection::ClassId;
    use r_engine_vm::reflection::Reflection;
    mod tests;
    include!("cost/kept_tests.rs");
}
mod alloc {
    use r_engine_vm::alloc::*;
    mod tests;
}
mod boundary {
    use ::rustc_hash::FxHashSet;
    use r_engine_vm::boundary::*;
    mod tests;
}
mod content_id {
    use r_engine_vm::content_id::*;
    mod tests;
}
mod env_track {
    use ::std::sync::OnceLock;
    use ::std::sync::atomic::Ordering;
    use r_engine_vm::env_track::*;
    mod tests;
}
mod luau_profile {
    use ::rustc_hash::FxHashMap;
    use r_engine_vm::luau_profile::*;
    pub(crate) mod folded_tests;
}
mod lune_json {
    use ::serde_json::Value as Json;
    use r_engine_project::lune_json::*;
    mod tests;
}
mod microprofile {
    use r_engine_vm::microprofile::*;
    mod tests;
}
mod rojo {
    use ::std::path::Path;
    use r_engine_project::rojo::*;
    mod tests;
}
mod sort {
    use r_engine_vm::sort::*;
    use r_engine_vm::sort::order::by;
    use r_engine_vm::sort::order::by_key;
    mod tests;
}
mod timing {
    use r_engine_vm::timing::*;
    mod tests;
}
mod value {
    use r_engine_vm::reflection::Reflection;
    use r_engine_vm::value::*;
    mod tests;
}
#[cfg(all(windows, target_pointer_width = "64"))]
mod script_pages {
    use r_engine_vm::script_pages::*;
    mod tests;
}
