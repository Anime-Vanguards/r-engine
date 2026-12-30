//! Service and input installation that also needs GUI layout.

pub use r_engine_vm::boundary;
pub mod cost {
    pub use r_engine_engine::dispatch::cost::in_services::*;
    pub use r_engine_vm::cost::*;
}
pub use r_engine_engine::dom;
pub mod gui {
    pub use r_engine_gui::gui::*;
    pub mod layout {
        pub use r_engine_gui::gui::layout::install::set_focused_box;
    }
}
pub mod instance {
    pub use r_engine_engine::instance::*;
    pub use r_engine_engine::dispatch::instance::in_services::set_parent;
    pub use r_engine_engine::scene::instance::in_world::notify_changed;
    pub use r_engine_engine::scene::instance::in_world::raw_set;
}
pub mod loopback {
    pub mod remotes {
        pub(crate) use r_engine_engine::playback::loopback::remotes::in_sound::fire_on_copies;
    }
    pub mod replicate {
        #[doc(hidden)]
        pub mod in_guiserv;
        pub(crate) use crate::input::dom::flags;
        pub(crate) use crate::input::loopback::replicate::in_guiserv::adopt;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::loopback::bridge::Bridge;
        pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::Hidden;
    }
    pub(crate) use r_engine_engine::loopback::bridge::Bridge;
    pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
}
pub mod lua {
    pub use r_engine_engine::lua::*;
    pub mod convert {
        pub use r_engine_engine::runtime::lua::convert::in_script::to_lua;
        pub use r_engine_engine::lua::convert::*;
    }
    pub mod instance {
        pub(crate) use r_engine_engine::dispatch::lua::instance::in_services::set_parent;
        pub(crate) use r_engine_engine::playback::lua::instance::in_sound::set_property;
    }
    pub use r_engine_engine::runtime::lua::types;
}
pub use r_engine_vm::reflection;
pub mod scheduler {
    pub use r_engine_engine::scheduler::*;
    pub use r_engine_engine::dispatch::scheduler::in_services::flush_deferred;
}
pub mod scripts {
    pub(crate) use r_engine_luacore::scripts::in_luacore::current_scripted;
}
pub mod services {
    pub use crate::behaviors::services::*;
    pub mod context_actions;
    #[doc(hidden)]
    pub mod in_guiserv;
    pub use r_engine_guiserv::services::input_actions;
    pub use r_engine_guiserv::services::localization;
    #[doc(hidden)]
    pub mod text_focus;
    pub mod tools {
        pub use r_engine_engine::dispatch::services::tools::*;
        #[doc(hidden)]
        pub mod in_guiserv;
        pub(crate) use crate::input::instance as core;
        pub(crate) use crate::input::services::tools::in_guiserv::clicked;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::Reflection;
        pub(crate) use r_engine_vm::scheduler::in_base::Muted;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::in_engine::State;
        pub(crate) use r_engine_engine::loopback::bridge::Msg;
        pub(crate) use r_engine_engine::services::in_engine::in_data_model;
        pub(crate) use r_engine_kinds::loopback::bridge::in_kinds::ToolAct;
        pub(crate) use r_engine_kinds::services::tools::in_kinds::Names;
    }
    pub use r_engine_guiserv::services::tween;
    pub(crate) use crate::input::instance as core;
    pub(crate) use crate::input::lua::convert;
    pub(crate) use r_engine_engine::members::services::in_anim::FIRST;
    pub(crate) use r_engine_vm::reflection::K;
    pub(crate) use r_engine_vm::reflection::NameId;
    pub(crate) use r_engine_vm::value::Str;
    pub(crate) use r_engine_vm::value::Value;
    pub(crate) use r_engine_engine::in_engine::Engine;
    pub(crate) use r_engine_luacore::lua::in_luacore::raise;
    pub(crate) use r_engine_luacore::lua::in_luacore::values;
    pub(crate) use r_engine_engine::playback::lua::instance::in_sound::set_property;
}
pub use r_engine_engine::signal;
pub mod text_measure {
    pub use r_engine_gui::text_measure::in_gui::install;
}
pub use r_engine_vm::value;
pub mod world {
    pub mod camera {
        pub(crate) use r_engine_engine::runtime::world::camera::in_script::cast_name;
    }
    pub use r_engine_world::geometry::world::interact;
}
pub(crate) use r_engine_vm::dom::in_base::InstanceId;
pub(crate) use r_engine_vm::reflection::NameId;
pub(crate) use r_engine_vm::reflection::Reflection;
pub(crate) use r_engine_engine::in_engine::Engine;
pub(crate) use r_engine_engine::in_engine::State;
