//! Shared instance members, mesh data and animation curve evaluation.

pub mod animation {
    pub(crate) use r_engine_kinds::animation::in_kinds::TrackMsg;
    pub mod arc_cosine;
    pub mod keys;
    pub mod turns;
    pub mod sine;
    pub(crate) use keys as curve;
}
#[cfg(feature = "meshes")]
pub(crate) use r_engine_vm::alloc;
pub(crate) use r_engine_vm::boundary;
pub(crate) use r_engine_vm::content_id;
pub mod cost {
    pub use r_engine_vm::cost::*;
    #[doc(hidden)]
    pub mod in_anim;
    pub use in_anim::*;
}
pub mod derived {
    pub use crate::derived::*;
    #[doc(hidden)]
    pub mod in_anim;
    pub(crate) use crate::members::derived::in_anim::add_view;
    pub(crate) use r_engine_vm::reflection::NameId;
    pub(crate) use r_engine_vm::reflection::Reflection;
}
pub(crate) use crate::dom;
pub mod editable {
    pub(crate) use r_engine_kinds::editable::in_base::PIXEL_BYTES;
    pub(crate) use crate::editable::*;
}
#[cfg(any(feature = "meshes", feature = "bundles"))]
pub(crate) use crate::fetches;
pub(crate) use crate::files;
#[doc(hidden)]
pub mod in_anim;
pub(crate) use crate::in_engine;
pub mod instance {
    pub(crate) use crate::instance::*;
    pub(crate) use crate::scene::instance::in_world::raw_set;
}
pub mod loopback {
    pub mod replicate {
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::members::dom::flags;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::loopback::bridge::Msg;
        pub(crate) use crate::loopback::replicate::in_engine::Change;
        pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
        pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::To;
    }
    pub(crate) use crate::loopback::in_engine::Endpoint;
}
pub mod lua {
    pub use crate::lua::*;
    pub mod actors {
        pub use crate::runtime::lua::actors::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::lua::Args;
        pub(crate) use r_engine_kinds::lua::vms::in_kinds::Vm;
        pub(crate) use r_engine_luacore::lua::in_luacore::Ret;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        pub(crate) use crate::runtime::lua::vms::vm_key;
    }
    pub mod arguments {
        pub use r_engine_luacore::lua::arguments::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::lua::arguments::in_engine::is_datatype;
        pub(crate) use crate::lua::arguments::in_engine::null;
        pub(crate) use r_engine_kinds::lua::arguments::in_kinds::copy_price;
        pub(crate) use crate::runtime::lua::arguments::in_script;
        pub(crate) use crate::runtime::lua::arguments::in_script::Signature;
        pub(crate) use crate::runtime::lua::arguments::in_script::cast_name;
        pub(crate) use crate::runtime::lua::arguments::in_script::whole;
    }
    pub use crate::runtime::lua::bindable;
    pub mod cfunction {
        pub(crate) use crate::lua::cfunction::in_engine::charge_error_work;
    }
    pub mod convert {
        pub(crate) use crate::lua::convert::*;
        pub(crate) use crate::runtime::lua::convert::to_lua;
    }
    pub mod curve_keys {
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::members::world::frame;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::lua::Args;
        pub(crate) use r_engine_luacore::lua::in_luacore::lock_metatable;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        pub(crate) use crate::runtime::lua::curve_keys::in_script::mode_of;
        pub(crate) use crate::runtime::lua::curve_keys::in_script::number_of;
    }
    pub mod instance {
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::members::lua::convert;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
    }
    pub use crate::runtime::lua::modules;
    pub mod refs {
        pub(crate) use crate::lua::refs::in_engine::admit;
        pub(crate) use r_engine_luacore::lua::refs::*;
    }
    pub mod stand_ins {
        pub use crate::lua::stand_ins::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::members::instance as core;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        pub(crate) use crate::runtime::lua::stand_ins::in_script::connection;
    }
    pub mod vms {
        pub use crate::runtime::lua::vms::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::members::lua::vms::in_anim::value_crossed;
        pub(crate) use crate::in_engine::Engine;
    }
}
pub mod meshes;
pub mod meshes_collision {
    pub use r_engine_kinds::meshes_collision::*;
    #[doc(hidden)]
    pub mod in_anim;
    pub(crate) use crate::members::meshes_collision::in_anim::created;
    pub(crate) use crate::spatial::meshes_collision::in_physics::apply;
    pub(crate) use crate::spatial::meshes_collision::in_physics::created_from;
    pub(crate) use crate::spatial::meshes_collision::in_physics::fidelity_name;
    pub(crate) use crate::spatial::meshes_collision::in_physics::install;
}
pub mod profiler {
    pub(crate) use r_engine_vm::profiler::attribution;
}
pub mod project {
    pub use crate::project::*;
    #[cfg(feature = "bundles")]
    pub mod model_assets {
        pub use crate::project::model_assets::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub use in_anim::{fetching_asset, load_asset};
        pub(crate) use in_engine::{asset_file, plan_downloaded};
    }
}
pub mod scheduler {
    pub use crate::scheduler::*;
    #[doc(hidden)]
    pub mod in_anim;
    pub(crate) use r_engine_vm::value::Value;
    pub(crate) use crate::in_engine::Engine;
}
pub mod services {
    pub mod context_actions {
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        pub(crate) use crate::runtime::world::camera::in_script::cast_name;
    }
    #[doc(hidden)]
    pub mod in_anim;
    pub(crate) use crate::services::in_engine;
    pub mod tween {
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::members::lua::convert;
        pub(crate) use r_engine_vm::reflection::EnumItemId;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise;
    }
    pub(crate) use crate::members::services::in_anim::FIRST;
    pub(crate) use crate::members::services::in_anim::method;
    pub(crate) use crate::members::services::in_anim::strings;
    pub(crate) use crate::lua::Args;
    pub(crate) use crate::services::in_engine::Behaviors;
    pub(crate) use crate::services::in_engine::MethodFn;
    pub(crate) use crate::services::in_engine::getter;
    pub(crate) use crate::services::in_engine::in_data_model;
}
pub(crate) use r_engine_vm::sort;
pub(crate) use r_engine_vm::value;
pub mod world {
    pub use crate::scene::world::*;
    pub mod gravity {
        #[doc(hidden)]
        pub mod in_anim;
        pub(crate) use crate::members::world::frame;
        pub(crate) use crate::members::world::joints;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use r_engine_kinds::world::gravity::in_kinds::Setup;
        pub(crate) use crate::scene::world::gravity::in_world::part_point;
    }
    #[doc(hidden)]
    pub mod in_anim;
    pub mod joints {
        pub(crate) use crate::spatial::world::joints::*;
        pub(crate) use crate::scene::world::joints::in_world::move_alone;
    }
    pub(crate) use crate::members::instance as core;
    pub(crate) use crate::members::lua::convert;
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    pub(crate) use r_engine_vm::value::Value;
    pub(crate) use crate::in_engine::Engine;
    pub(crate) use crate::in_engine::State;
    pub(crate) use crate::world::in_engine::hung_from;
    pub(crate) use crate::world::in_engine::name;
}
pub(crate) use r_engine_vm::dom::in_base::InstanceId;
pub(crate) use r_engine_vm::in_base::Extension;
pub(crate) use r_engine_vm::in_base::ScriptError;
pub(crate) use r_engine_vm::in_base::state_dir;
pub(crate) use r_engine_vm::reflection::ClassId;
pub(crate) use r_engine_vm::reflection::NameId;
pub(crate) use r_engine_vm::reflection::Reflection;
pub(crate) use crate::in_engine::Engine;
pub(crate) use crate::in_engine::Hooks;
pub(crate) use crate::in_engine::State;
