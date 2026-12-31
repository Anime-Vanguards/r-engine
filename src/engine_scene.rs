//! Scene operations shared by controllers, animation and the public world API.

pub(crate) use r_engine_vm::boundary;
pub mod cost {
    pub use r_engine_vm::cost::*;
    #[doc(hidden)]
    pub mod in_world;
    pub use in_world::*;
}
pub mod derived {
    pub use crate::derived::*;
    #[doc(hidden)]
    pub mod in_world;
    pub(crate) use crate::scene::instance::in_world::raw_set;
    pub(crate) use r_engine_vm::derived::in_base::brick_color3;
    pub(crate) use r_engine_vm::derived::in_base::material_variant_physics;
    pub(crate) use r_engine_vm::reflection::Reflection;
    pub(crate) use r_engine_vm::value::Value;
}
pub mod dom {
    pub use crate::dom::*;
    #[doc(hidden)]
    pub mod in_world;
    pub(crate) use r_engine_vm::reflection::NameId;
    pub(crate) use r_engine_vm::value::Value;
}
pub(crate) use r_engine_vm::env_track;
pub mod gui {
    pub mod rich_text {
        #[doc(hidden)]
        pub mod in_world;
        pub(crate) use crate::scene::gui::rich_text::in_world::text_changed;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::K;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::reflection::Reflection;
        pub(crate) use crate::in_engine::State;
    }
}
pub(crate) use crate::in_engine;
pub mod instance {
    pub use crate::instance::*;
    #[doc(hidden)]
    pub mod in_world;
    pub(crate) use crate::scene::instance::in_world::notify_changed;
    pub(crate) use crate::scene::instance::in_world::raw_set;
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    pub(crate) use r_engine_vm::reflection::K;
    pub(crate) use r_engine_vm::reflection::NameId;
    pub(crate) use r_engine_vm::reflection::Reflection;
    pub(crate) use r_engine_vm::value::Value;
    pub(crate) use crate::in_engine::Hooks;
    pub(crate) use crate::in_engine::State;
    pub(crate) use r_engine_luacore::instance::in_luacore::is_value_object;
}
pub mod loopback {
    pub(crate) use crate::loopback::bridge;
    pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
}
pub mod lua {
    pub(crate) use crate::lua::*;
    pub mod types {
        pub(crate) use r_engine_kinds::lua::types::in_kinds::LSignal;
    }
}
pub(crate) use crate::project;
pub(crate) use r_engine_vm::reflection;
pub(crate) use crate::scheduler;
pub(crate) use crate::scripts;
pub mod services {
    #[doc(hidden)]
    pub mod body_colors;
    pub mod collections {
        #[doc(hidden)]
        pub mod in_world;
        pub(crate) use crate::scene::services::collections::in_world::property_changed;
        pub(crate) use crate::scene::services::query;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::K;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::State;
    }
    pub mod physics {
        #[doc(hidden)]
        pub mod in_world;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::in_engine::State;
        pub(crate) use crate::services::physics::in_engine::Groups;
        pub(crate) use crate::services::physics::in_engine::query_mask;
        pub(crate) use r_engine_kinds::services::physics::in_kinds::Owner;
    }
    pub mod query {
        #[doc(hidden)]
        pub mod in_world;
        pub(crate) use crate::scene::services::query::in_world::may_match;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_kinds::services::query::in_kinds::ClassFilter;
        pub(crate) use r_engine_kinds::services::query::in_kinds::Selector;
    }
    pub(crate) use crate::services::in_engine::Behaviors;
    pub(crate) use crate::services::in_engine::MethodFn;
    pub(crate) use crate::services::in_engine::find_service;
    pub(crate) use crate::services::in_engine::getter;
}
pub(crate) use r_engine_vm::sort;
pub mod styles {
    #[doc(hidden)]
    pub mod in_world;
    pub(crate) use crate::scene::styles::in_world::before_changed;
    pub(crate) use crate::scene::styles::in_world::gui_state_changing;
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    pub(crate) use r_engine_vm::reflection::Reflection;
    pub(crate) use r_engine_vm::value::Value;
    pub(crate) use crate::in_engine::Hooks;
    pub(crate) use crate::in_engine::State;
    pub(crate) use r_engine_kinds::styles::in_kinds::Names;
}
pub(crate) use r_engine_vm::value;
pub mod world;
pub(crate) use r_engine_vm::dom::in_base::InstanceId;
pub(crate) use r_engine_vm::reflection::ClassId;
pub(crate) use r_engine_vm::reflection::K;
pub(crate) use r_engine_vm::reflection::NameId;
pub(crate) use r_engine_vm::reflection::Reflection;
pub(crate) use r_engine_vm::value::Value;
pub(crate) use crate::in_engine::Engine;
pub(crate) use crate::in_engine::Hooks;
pub(crate) use crate::in_engine::State;

// Shared by the camera and fixed bindings. Cache the names per engine, never the place's value.
struct AuthorityNames(Option<(NameId, r_engine_vm::reflection::EnumItemId)>);
impl crate::Extension for AuthorityNames {}

/// Whether the place runs under Server Authority
#[doc(hidden)]
pub fn server_authority(engine: &Engine) -> bool {
    let names = engine.extension_or_insert_with(|| AuthorityNames(
        engine.reflection.name_id("AuthorityMode").zip(engine.reflection.enum_item("AuthorityMode", "Server"))
    ));
    let Some((mode, server)) = names.0 else { return false };
    matches!(engine.state.borrow().dom.raw_get(engine.world().workspace, mode), Some(Value::EnumItem(item)) if *item == server)
}
