//! The crate r-engine-lualib, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};

pub(crate) use r_engine_engine::boundary;
pub(crate) use r_engine_engine::client_profile;
pub mod cost {
    pub(crate) use r_engine_engine::dispatch::cost::in_services::text_localization_at;
    pub(crate) use r_engine_engine::members::cost::read_property_extra;
    pub use r_engine_engine::cost::*;
    #[doc(hidden)]
    pub mod in_lualib;
    pub use in_lualib::*;
}
pub mod derived {
    pub(crate) use r_engine_engine::members::derived::in_anim;
    pub use r_engine_engine::derived::*;
    #[doc(hidden)]
    pub mod in_lualib;
    pub(crate) use crate::instance as core;
    pub(crate) use r_engine_engine::members::derived::in_anim::BODY_LIMBS;
    pub(crate) use r_engine_engine::members::derived::in_anim::view_behaviours;
    pub(crate) use r_engine_engine::derived::in_base::VariantNames;
    pub(crate) use r_engine_engine::derived::in_base::part_color;
    pub(crate) use r_engine_engine::derived::in_base::material_physical_properties;
    pub(crate) use r_engine_engine::derived::in_base::part_brick_color;
    pub(crate) use r_engine_engine::dom::in_base::InstanceId;
    pub(crate) use r_engine_engine::reflection::ClassId;
    pub(crate) use r_engine_engine::reflection::NameId;
    pub(crate) use r_engine_engine::value::Value;
    pub(crate) use r_engine_engine::scene::derived::in_world::color_view;
    pub(crate) use r_engine_engine::scene::derived::in_world::shown_brick_color;
    pub(crate) use r_engine_engine::scene::instance::in_world::raw_set;
}
pub(crate) use r_engine_engine::dom;
pub(crate) use r_engine_engine::in_engine;
pub mod instance {
    pub(crate) use r_engine_engine::instance::*;
    pub(crate) use r_engine_engine::gui_state::instance::in_gui::property_signal;
    pub(crate) use r_engine_engine::dispatch::instance::in_services::add_tag;
    pub(crate) use r_engine_engine::dispatch::instance::in_services::remove_tag;
    pub(crate) use r_engine_engine::dispatch::instance::in_services::set_attribute;
    pub(crate) use r_engine_engine::dispatch::instance::in_services::set_parent;
    pub(crate) use r_engine_engine::scene::instance::in_world::notify_changed;
    pub(crate) use r_engine_engine::scene::instance::in_world::raw_set;
}
pub mod loopback {
    pub mod replicate {
        #[doc(hidden)]
        pub mod in_lualib;
        pub(crate) use crate::dom::flags;
        pub(crate) use crate::loopback::replicate::in_lualib::replication;
        pub(crate) use r_engine_engine::dom::in_base::InstanceId;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::in_engine::State;
        pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::stays_on_server;
    }
}
pub mod lua {
    pub mod globals { pub use r_engine_engine::dispatch::lua::globals::in_services::missing_child; }
    pub use r_engine_engine::lua::*;
    pub use r_engine_engine::runtime::lua::actors;
    pub use r_engine_engine::runtime::lua::bindable;
    pub mod convert {
        pub(crate) use r_engine_engine::runtime::lua::convert::in_script::to_lua;
        pub(crate) use r_engine_engine::lua::convert::*;
    }
    pub mod instance;
    pub use r_engine_engine::runtime::lua::modules;
    pub mod raw {
        pub use r_engine_engine::lua::raw::*;
        #[doc(hidden)]
        pub mod in_lualib;
        pub(crate) use crate::dom::flags;
        pub(crate) use crate::instance as core;
        pub(crate) use r_engine_engine::dom::in_base::InstanceId;
        pub(crate) use r_engine_engine::reflection::ClassId;
        pub(crate) use r_engine_engine::reflection::K;
        pub(crate) use r_engine_engine::reflection::NameId;
        pub(crate) use r_engine_engine::value::Value;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::lua::raw::in_luacore::ENTRY_HANDLER;
        pub(crate) use r_engine_engine::lua::raw::in_luacore::Out;
        pub(crate) use r_engine_engine::lua::raw::in_luacore::REGISTRY;
        pub(crate) use r_engine_engine::lua::raw::in_luacore::arg_bytes;
        pub(crate) use r_engine_engine::lua::raw::in_luacore::guard;
        pub(crate) use r_engine_engine::lua::raw::in_luacore::lua_clonetable;
        pub(crate) use r_engine_engine::lua::raw::in_luacore::namecalled;
        pub(crate) use r_engine_engine::lua::raw::in_luacore::param_text;
        pub(crate) use r_engine_engine::lua::raw::in_luacore::push_bytes;
        pub(crate) use r_engine_engine::lua::raw::in_luacore::record_call;
        pub(crate) use r_engine_engine::lua::raw::in_luacore::recursive_flag;
        pub(crate) use r_engine_engine::dispatch::lua::raw::in_services::charge_method;
        pub(crate) use r_engine_engine::dispatch::lua::raw::in_services::events_at_once;
        pub(crate) use r_engine_engine::dispatch::lua::raw::in_services::method_member;
        pub(crate) use r_engine_engine::dispatch::lua::raw::in_services::namecall_finish;
        pub(crate) use r_engine_engine::dispatch::lua::raw::in_services::namecall_general;
        pub(crate) use r_engine_engine::dispatch::lua::raw::in_services::namecall_listed;
        pub(crate) use r_engine_engine::dispatch::lua::raw::in_services::push_value;
    }
    pub mod refs {
        pub(crate) use r_engine_engine::lua::refs::in_engine::admit;
        pub(crate) use r_engine_engine::lua::refs::*;
    }
    pub mod shared_table;
    pub mod stubs {
        #[doc(hidden)]
        pub mod in_lualib;
        #[doc(hidden)]
        pub mod scale_to;
        pub(crate) use crate::lua::modules;
        pub(crate) use crate::lua::stubs::in_lualib::{shows_image, unshow_image};
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::lua::instance_value;
        pub(crate) use r_engine_engine::playback::lua::stubs::in_sound::STUBS;
    }
    pub(crate) use r_engine_engine::runtime::lua::thread_safety;
    pub use r_engine_engine::runtime::lua::types;
    pub(crate) use r_engine_engine::lua::in_luacore::create_boxed_fn;
    pub(crate) use r_engine_engine::lua::in_luacore::create_boxed_val2;
    pub(crate) use r_engine_engine::dispatch::lua::in_services::library_function;
    pub(crate) use r_engine_engine::dispatch::lua::in_services::wrapped;
}
pub mod luau_profile {
    pub(crate) use r_engine_engine::luau_profile::in_engine::ApiCall;
}
pub mod player_scripts {
    pub(crate) use r_engine_engine::in_engine::animate;
}
pub(crate) use r_engine_engine::profiler;
pub(crate) use r_engine_engine::dispatch::project;
pub(crate) use r_engine_engine::reflection;
pub(crate) use r_engine_engine::scheduler;
pub mod services {
    pub(crate) use r_engine_engine::dispatch::services::*;
    pub(crate) use r_engine_engine::members::services::in_anim::FIRST;
}
pub(crate) use r_engine_engine::sort;
pub(crate) use r_engine_engine::gui_state::styles;
pub(crate) use r_engine_engine::trace;
pub(crate) use r_engine_engine::value;
pub mod world {
    pub(crate) use r_engine_engine::scene::world::*;
    pub(crate) use r_engine_engine::scene::world::camera;
    pub mod joints {
        pub(crate) use r_engine_engine::world::joints::in_engine;
        pub(crate) use r_engine_engine::scene::world::joints::store_pivot;
    }
    pub mod physics {
        pub mod humanoid {
            pub mod scale {
                pub(crate) use r_engine_engine::dispatch::world::physics::humanoid::scale::in_services;
            }
        }
    }
}
pub(crate) use r_engine_engine::dom::in_base::InstanceId;
pub(crate) use r_engine_engine::in_base::UnemulatedMode;
pub(crate) use r_engine_engine::reflection::ClassId;
pub(crate) use r_engine_engine::reflection::K;
pub(crate) use r_engine_engine::reflection::NameId;
pub(crate) use r_engine_engine::reflection::Reflection;
pub(crate) use r_engine_engine::in_engine::Engine;
pub(crate) use r_engine_engine::in_engine::State;
