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

pub use ::std::cell::RefCell;
pub use ::std::rc::Rc;
pub use r_engine::*;
pub(crate) mod hooks_tests;
pub use r_engine_test_help::{test_harness, test_script, test_temp, test_wait};
pub mod dom {
    pub use ::rustc_hash::FxHashMap;
    pub use ::std::rc::Rc;
    pub use r_engine::dom::*;
#[allow(unused_imports)] use r_engine::lua::shared_table::EntriesInLualib as _;
    pub use r_engine::reflection::ClassId;
    pub use r_engine::reflection::K;
    pub use r_engine::reflection::NameId;
    pub use r_engine::reflection::Reflection;
    pub use r_engine::value::Str;
    pub use r_engine::value::Value;
    pub(crate) mod tests;

/// A table bound to the thread's shared defaults answers a reflection of its own from a table of its own.
#[test]
fn a_defaults_table_is_shared_only_for_the_reflection_it_is_bound_to() {
    let shared = Reflection::shared().unwrap();
    let own = Reflection::load().unwrap();
    assert_ne!(shared.unique(), own.unique(), "every reflection has a number of its own");
    assert_ne!(own.unique(), Reflection::load().unwrap().unique());
    let part = shared.class_id("Part").unwrap();
    let name = K::Name as NameId;
    let mut defaults = Defaults::default();
    defaults.ensure(&shared, part);
    assert!(defaults.shared.is_some(), "bound to the thread's table for the shared reflection");
    let named = |defaults: &Defaults, class: ClassId, text: &str| matches!(defaults.get(class, name), Some(Value::String(found)) if found.as_bytes() == text.as_bytes());
    assert!(named(&defaults, part, "Part"));
    // the same table asked with another reflection: let go of the shared table, never written into it
    let folder = own.class_id("Folder").unwrap();
    let shared_cell_set = |class: ClassId| shared_defaults(&shared).unwrap().per_class[class as usize].get().is_some();
    let before = shared_cell_set(folder);
    defaults.ensure(&own, folder);
    assert!(defaults.shared.is_none() && defaults.own_owner == Some(own.unique()), "its own from here on");
    assert_eq!(shared_cell_set(folder), before, "the shared table's cell of that class id is not written with another reflection's defaults");
    assert!(named(&defaults, folder, "Folder"));
    // and it does not bind again
    defaults.ensure(&shared, part);
    assert!(defaults.shared.is_none());
    assert!(named(&defaults, part, "Part"));
}
    pub mod published {
        pub use ::glam::Vec3;
        pub use r_engine::dom::Dom;
        pub use r_engine::dom::Props;
        pub use r_engine::dom::published::*;
        pub use r_engine::value::Value;
        pub(crate) mod tests;
    }
}
pub mod emulator {
    pub use ::std::time::Instant;
    pub use r_engine::Engine;
    pub use r_engine::emulator::*;
    pub use r_engine::mount::ProjectSpec;
    pub(crate) mod tests;
}
pub mod hostcall {
    pub use ::std::ffi::OsString;
    pub use ::std::io::ErrorKind;
    pub use ::std::io::Read;
    pub use ::std::io::Write;
    pub use ::std::net::SocketAddr;
    pub use ::std::net::TcpStream;
    pub use ::std::sync::Mutex;
    pub use ::std::time::Duration;
    pub use ::std::time::Instant;
    pub use r_engine::hostcall::*;
    pub(crate) mod tests;
}
pub mod lua {
    pub use r_engine::lua::*;
    pub mod arguments {
        pub use ::mlua::prelude::Lua;
        pub use ::mlua::prelude::LuaMultiValue;
        pub use ::mlua::prelude::LuaValue;
        pub use ::std::rc::Rc;
        pub use r_engine::lua::arguments::*;
        pub use r_engine::lua::typeof_value;
        pub(crate) mod tests;
    }
    pub mod bindable {
        pub use ::mlua::prelude::Lua;
        pub use ::mlua::prelude::LuaFunction;
        pub use ::mlua::prelude::LuaValue;
        pub use r_engine::lua::bindable::*;
        pub use r_engine::value::Value;
        pub(crate) mod tests;
    }
    pub mod capabilities {
        pub use ::mlua::Lua;
        pub use r_engine::Engine;
        pub use r_engine::lua::capabilities::*;
        pub use r_engine::services::reflection_data;
        pub(crate) mod tests;
    }
    pub mod globals {
        pub use ::mlua::prelude::Lua;
        pub use r_engine::lua::globals::*;
        pub use r_engine::lua::modules;
        pub(crate) mod tests;
    }
    pub mod listed_members {
        pub use r_engine::lua::listed_members::*;
        pub use r_engine::services::reflection_data;
        pub(crate) mod tests;
    }
    pub mod modules {
        pub use ::mlua::prelude::Lua;
        pub use ::mlua::prelude::LuaFunction;
        pub use ::mlua::prelude::LuaResult;
        pub use ::mlua::prelude::LuaTable;
        pub use ::mlua::prelude::LuaValue;
        pub use ::std::rc::Rc;
        pub use r_engine::Engine;
        pub use r_engine::lua::instance_value;
        pub use r_engine::lua::modules::*;
        pub use r_engine::lua::modules::store::StoredBytes;
        pub(crate) mod tests;
        pub mod store {
            pub use ::mlua::prelude::Lua;
            pub use ::mlua::prelude::LuaTable;
            pub use ::mlua::prelude::LuaValue;
            pub use ::std::path::Path;
            pub use ::std::path::PathBuf;
            pub use ::std::sync::Arc;
            pub use ::std::sync::atomic::Ordering;
            pub use ::std::time::Instant;
            pub use r_engine::lua::modules::store::*;
            pub(crate) mod tests;
        }
    }
    pub mod normalize {
        pub use r_engine::lua::normalize::*;
        pub(crate) mod tests;
    }
    pub mod secret {
        pub use ::std::rc::Rc;
        pub use r_engine::lua::secret::*;
        pub(crate) mod tests;
    }
    pub mod shared_table {
        pub use ::mlua::prelude::Lua;
        pub use ::mlua::prelude::LuaAnyUserData;
        pub use ::mlua::prelude::LuaTable;
        pub use ::mlua::prelude::LuaValue;
        pub use ::std::cell::Cell;
        pub use ::std::cell::RefCell;
        pub use ::std::rc::Rc;
        pub use r_engine::lua::Flow;
        pub use r_engine::lua::bindable;
        pub use r_engine::lua::shared_table::*;
        pub(crate) mod tests;
    }
    pub mod sides {
        pub use ::mlua::prelude::Lua;
        pub use r_engine::Engine;
        pub use r_engine::lua::sides::*;
        pub(crate) mod tests;
    }
    pub mod stand_ins {
        pub use ::mlua::prelude::Lua;
        pub use ::std::rc::Rc;
        pub use r_engine::Engine;
        pub use r_engine::lua::stand_ins::*;
        pub(crate) mod tests;
    }
    pub mod thread_safety {
        pub use r_engine::lua::thread_safety::*;
        pub(crate) mod tests;
    }
    pub mod types {
        pub use r_engine::lua::types::*;
        pub(crate) mod tests;
    }
    pub mod users {
        pub use r_engine::lua::users::*;
        pub(crate) mod tests;
    }
    pub mod builtins {
        pub use ::mlua::ffi;
        pub use ::mlua::prelude::LuaError;
        pub use ::mlua::prelude::LuaFunction;
        pub use ::mlua::prelude::LuaMultiValue;
        pub use ::mlua::prelude::LuaResult;
        pub use ::mlua::prelude::LuaString;
        pub use ::mlua::prelude::LuaValue;
        pub use ::std::ffi::c_int;
        pub use r_engine::lua::builtins::*;
        mod tests;
    }
    pub mod raw {
        pub use r_engine::lua::raw::*;
        pub use ::std::panic::AssertUnwindSafe;
        pub use ::std::panic::catch_unwind;
        pub use ::mlua::ffi;
        pub use r_engine::Engine;
        pub use ::mlua::prelude::Lua;
        pub use ::mlua::prelude::FromLuaMulti;
        pub use ::mlua::prelude::LuaAnyUserData;
        pub use ::mlua::prelude::LuaFunction;
        pub use ::mlua::prelude::LuaTable;
        pub use ::mlua::prelude::LuaValue;
        mod instance_cache_tests;
    }
}
pub mod lune_run {
    pub use ::mlua::prelude::Lua;
    pub use ::mlua::prelude::LuaResult;
    pub use ::mlua::prelude::LuaTable;
    pub use ::serde_json::Value as Json;
    pub use ::std::cell::Cell;
    pub use ::std::fs;
    pub use ::std::rc::Rc;
    pub use ::std::sync::atomic::Ordering;
    pub use ::std::time::Duration;
    pub use ::std::time::Instant;
    pub use r_engine::lune_run::*;
    pub(crate) mod tests;
}
pub mod reflection {
    pub use ::rustc_hash::FxHashSet;
    pub use r_engine::reflection::*;
    pub(crate) mod tests;
    pub mod members {
        pub use ::rustc_hash::FxHashMap;
        pub use ::std::ptr;
        pub use r_engine::reflection::BEHAVIOR_METHODS;
        pub use r_engine::reflection::BEHAVIOR_PROPERTIES;
        pub use r_engine::reflection::ClassInfo;
        pub use r_engine::reflection::NameId;
        pub use r_engine::reflection::Reflection;
        pub use r_engine::reflection::list;
        pub use r_engine::reflection::members::*;
        pub use r_engine::reflection::text;
        pub use r_engine::value::Value;
        pub(crate) mod tests;
    }
}
pub mod services {
    pub use r_engine::services::*;
    pub mod clock {
        pub use r_engine::services::clock::*;
        pub(crate) mod tests;
    }
    pub mod encoding {
        pub use ::mlua::prelude::Lua;
        pub use ::mlua::prelude::LuaMultiValue;
        pub use ::mlua::prelude::LuaValue;
        pub use r_engine::lua::Args;
        pub use r_engine::services::encoding::*;
        mod tests;
        pub mod digest {
            pub use r_engine::services::encoding::digest::*;
            pub(crate) mod tests;
        }
    }
    pub mod json {
        pub use ::mlua::prelude::Lua;
        pub use ::mlua::prelude::LuaValue;
        pub use r_engine::Engine;
        pub use r_engine::services::json::*;
        pub(crate) mod tests;
    }
    pub mod query {
        pub use ::mlua::prelude::Lua;
        pub use ::mlua::prelude::LuaFunction;
        pub use ::mlua::prelude::LuaString;
        pub use ::mlua::prelude::LuaValue;
        pub use ::std::rc::Rc;
        pub use r_engine::Engine;
        pub use r_engine::InstanceId;
        pub use r_engine::Reflection;
        pub use r_engine::lua::instance_value;
        pub use r_engine::services::query::*;
        pub(crate) mod tests;
    }
    pub mod reflection_data {
        pub use r_engine::services::reflection_data::*;
        pub(crate) mod tests;
    }
    pub mod script_editor {
        pub use r_engine::services::script_editor::*;
        pub(crate) mod tests;
    }
    pub mod starting {
        pub use r_engine::services::starting::*;
        pub(crate) mod tests;
    }
    pub mod tween {
        pub use ::mlua::prelude::Lua;
        pub use ::mlua::prelude::LuaMultiValue;
        pub use ::mlua::prelude::LuaValue;
        pub use ::std::rc::Rc;
        pub use r_engine::Engine;
        pub use r_engine::instance as core;
        pub use r_engine::instance::Member;
        pub use r_engine::instance::WriteGate;
        pub use r_engine::lua::instance::assign;
        pub use r_engine::lua::instance::script_set_property_planned;
        pub use r_engine::lua::instance::write_plan;
        pub use r_engine::services::tween::*;
        pub use r_engine::value::Value;
        pub(crate) mod tests;
    }
    pub mod collections {
        pub use ::std::rc::Rc;
        pub use r_engine::Engine;
        pub use r_engine::services::collections::*;
        mod tests;
    }
    pub mod players {
        pub use ::std::rc::Rc;
        pub use r_engine::Engine;
        pub use r_engine::services::players::*;
        mod tests;
    }
}
pub mod signal {
    pub use r_engine::signal::*;
    pub use r_engine::value::Str;
    pub(crate) mod tests;
}
pub mod watchdog {
    pub use ::std::cell::Cell;
    pub use ::std::time::Duration;
    pub use ::std::time::Instant;
    pub use r_engine::watchdog::*;
    pub(crate) mod api_tests;
    pub(crate) mod tests;
}
pub mod sort {
    pub use r_engine::sort::*;
    pub use r_engine::sort::order::by;
    pub use r_engine::sort::order::by_key;
}
pub mod files {
    pub use r_engine::files::*;
    pub use r_engine_test_help::files::settle;
}
