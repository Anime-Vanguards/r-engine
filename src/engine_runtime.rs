//! Shared Luau value conversions, method bindings and execution support.

pub(crate) use r_engine_vm::alloc;
pub mod boot_pack {
    pub(crate) use r_engine_kinds::boot_pack::*;
    pub(crate) use r_engine_kinds::boot_pack::in_project::lookup_engine_bytecode;
}
pub(crate) use r_engine_vm::boundary;
pub mod cost {
    pub use r_engine_vm::cost::*;
    #[doc(hidden)]
    pub mod in_script;
    pub use in_script::*;
}
pub(crate) use crate::dom;
pub(crate) use r_engine_vm::env_track;
pub(crate) use crate::files;
pub(crate) use crate::in_engine;
pub mod loopback {
    pub mod copier {
        #[doc(hidden)]
        pub mod in_script;
        pub(crate) use in_script::rebuild_table;
    }
    pub mod wire {
        pub(crate) use r_engine_kinds::loopback::wire::in_kinds;
        #[doc(hidden)]
        pub mod in_script;
        pub(crate) use in_kinds::Wire;
        pub(crate) use in_script::{Delivered, rebuilt};
    }
}
pub mod lua {
    pub use crate::lua::*;
    pub mod actors;
    pub mod arguments {
        pub(crate) use crate::lua::arguments::in_engine;
        pub use r_engine_luacore::lua::arguments::*;
        #[doc(hidden)]
        pub mod in_script;
        pub(crate) use crate::runtime::lua::arguments::in_script::Signature;
        pub(crate) use crate::runtime::lua::arguments::in_script::cast_name;
        pub(crate) use r_engine_vm::reflection::ClassId;
        pub(crate) use crate::lua::arguments::in_engine::null;
    }
    pub mod bindable;
    pub mod builtins;
    pub mod cfunction {
        pub(crate) use crate::lua::cfunction::in_engine::charge_error_work;
        pub(crate) use r_engine_luacore::lua::cfunction::in_luacore::extra;
    }
    pub mod convert {
        pub use crate::lua::convert::*;
        #[doc(hidden)]
        pub mod in_script;
        pub use in_script::to_lua;
    }
    pub mod curve_keys {
        #[doc(hidden)]
        pub mod in_script;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise;
    }
    pub mod float_mode;
    pub mod globals {
        pub(crate) use crate::lua::globals::in_engine;
        #[doc(hidden)]
        pub mod in_script;
        pub(crate) use crate::runtime::lua::globals::in_script::randomseed;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use r_engine_kinds::lua::globals::in_kinds::memory_categories_set;
    }
    pub mod leaks;
    pub mod light_keys;
    pub mod listed_members {
        #[doc(hidden)]
        pub mod in_script;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::services::reflection_data::in_base::Caps;
        pub(crate) use crate::in_engine::Engine;
    }
    pub mod loading;
    pub mod modules;
    pub mod normalize;
    pub mod raw {
        pub(crate) use crate::lua::raw::*;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::stack_checked;
    }
    pub mod secret;
    #[doc(hidden)]
    pub mod shared_table {
        pub use crate::lua::shared_table::*;
        #[doc(hidden)]
        pub mod in_script;
        pub(crate) use in_script::{LSharedTable, fresh_handle, mark_value};
    }
    pub mod sides;
    pub mod stand_ins {
        pub use crate::lua::stand_ins::*;
        #[doc(hidden)]
        pub mod in_script;

        pub(crate) use crate::runtime::lua::types;
        pub(crate) use r_engine_vm::reflection::ClassId;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::signal::in_base::SignalId;
        pub(crate) use crate::in_engine::Engine;
    }
    #[doc(hidden)]
    pub mod simulation;
    pub mod thread_safety;
    pub mod types;
    pub mod users;
    pub mod vector_methods;
    pub mod vms;
}
pub(crate) use r_engine_vm::luau_profile;
pub(crate) use crate::profiler;
pub(crate) use crate::project;
pub(crate) use r_engine_vm::reflection;
pub mod scheduler {
    pub use crate::scheduler::*;
    #[doc(hidden)]
    pub mod in_script;
    pub(crate) use r_engine_vm::scheduler::in_base::Ran;
    pub(crate) use r_engine_vm::scheduler::in_base::Report;
    pub(crate) use crate::in_engine::Engine;
    pub(crate) use r_engine_kinds::scheduler::in_kinds::ThreadEnd;
}
pub(crate) use crate::scripts;
pub mod services {
    #[doc(hidden)]
    pub mod in_script;
    pub(crate) use crate::runtime::services::in_script::cast_name;
    pub(crate) use crate::runtime::services::in_script::connected;
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    pub(crate) use r_engine_vm::reflection::K;
    pub(crate) use r_engine_vm::reflection::NameId;
    pub(crate) use crate::in_engine::Engine;
    pub(crate) use crate::services::in_engine::find_service;
}
pub(crate) use crate::signal;
pub(crate) use r_engine_vm::sort;
pub(crate) use r_engine_vm::testing;
pub(crate) use r_engine_vm::timing;
pub(crate) use r_engine_vm::value;
pub mod world {
    pub mod camera {
        #[doc(hidden)]
        pub use crate::world::camera::in_engine as in_script;
    }
}
pub(crate) use r_engine_vm::dom::in_base::InstanceId;
pub(crate) use r_engine_vm::in_base::RunContext;
pub(crate) use r_engine_vm::reflection::ClassId;
pub(crate) use r_engine_vm::reflection::K;
pub(crate) use r_engine_vm::reflection::NameId;
pub(crate) use crate::in_engine::Engine;
pub(crate) use crate::in_engine::State;
