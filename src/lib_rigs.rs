//! Luau global installation and player bindings.

pub mod animation {
    pub use r_engine_anim::animation::source;
}
pub use r_engine_vm::boundary;
pub use r_engine_engine::client_profile;
pub mod cost {
    pub use r_engine_vm::cost::*;
    #[doc(hidden)]
    pub use r_engine_lualib::cost::in_lualib;
    pub use in_lualib::*;
}
pub use r_engine_vm::env_track;
pub use r_engine_engine::instance;
pub mod lua {
    pub use r_engine_engine::lua::*;
    pub use r_engine_engine::runtime::lua::actors;
    pub mod arguments {
        pub use r_engine_engine::runtime::lua::arguments::in_script;
    }
    pub use r_engine_engine::runtime::lua::bindable;
    pub mod builtins {
        pub use r_engine_script::lua::builtins::in_services::coroutine_function;
        pub use r_engine_script::lua::builtins::in_services::output_function;
        pub(crate) use r_engine_script::lua::builtins::in_services::require_function;
    }
    pub use r_engine_engine::dispatch::lua::cfunction;
    pub use r_engine_engine::lua::convert;
    pub mod globals;
    pub use r_engine_lualib::lua::instance;
    pub mod loading {
        pub use r_engine_engine::runtime::lua::loading::*;
        pub use r_engine_engine::dispatch::lua::loading::in_services::loadmodule;
    }
    pub mod modules {
        pub use r_engine_engine::runtime::lua::modules::*;
        pub(crate) use r_engine_engine::dispatch::lua::modules::in_services::require_begin_in;
    }
    pub use r_engine_engine::runtime::lua::normalize;
    pub mod raw {
        pub use r_engine_engine::lua::raw::*;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::BridgeSlot;
        pub use r_engine_engine::dispatch::lua::raw::in_services::instance_new_function;
    }
    pub mod refs {
        pub use r_engine_engine::lua::refs::in_engine::admit;
        pub use r_engine_luacore::lua::refs::*;
    }
    pub use r_engine_lualib::lua::shared_table;
    pub mod stubs {
        #[doc(hidden)]
        pub use r_engine_lualib::lua::stubs::in_lualib;
        pub(crate) use crate::rigs::lua::stubs::in_lualib::add_joined_profile;
        pub(crate) use crate::rigs::lua::stubs::in_lualib::set_missing;
    }
    pub use r_engine_engine::runtime::lua::types;
    pub use r_engine_engine::runtime::lua::vector_methods;
    pub use r_engine_engine::runtime::lua::vms;
    pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_fn;
    pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_unit;
    pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_val;
    pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_void;
    pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_void_val;
    pub use r_engine_engine::dispatch::lua::cfunction::over_rust as named;
    pub use r_engine_engine::dispatch::lua::in_services::library_function;
}
pub mod profiler {
    pub use r_engine_vm::profiler::attribution;
}
pub use r_engine_engine::scheduler;
pub mod services {
    pub use crate::behaviors::services::*;
    pub mod players {
        #[doc(hidden)]
        pub mod in_lualib;
        pub(crate) use crate::rigs::instance as core;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::K;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::scheduler::in_base::Muted;
        pub(crate) use r_engine_engine::in_engine::Engine;
    }
}
pub use r_engine_vm::value;
pub mod world {
    pub mod default_listener {
        pub(crate) use r_engine_engine::scene::world::default_listener::in_world::joined;
    }
}
pub(crate) use r_engine_vm::dom::in_base::InstanceId;
pub(crate) use r_engine_vm::in_base::stack_frames;
pub(crate) use r_engine_vm::reflection::K;
pub(crate) use r_engine_vm::reflection::NameId;
pub(crate) use r_engine_vm::reflection::Reflection;
pub(crate) use r_engine_engine::in_engine::Engine;
pub(crate) use r_engine_engine::in_engine::State;
