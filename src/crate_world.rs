//! The crate r-engine-world, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_vm::alloc;
pub mod animation {
    pub use r_engine_kinds::animation::in_kinds;
}
pub mod boot_pack {
    pub use r_engine_kinds::boot_pack::*;
}
pub use r_engine_vm::boundary;
pub mod census {
    pub use r_engine_engine::census::*;
}
pub use r_engine_engine::client_profile;
pub use r_engine_vm::content_id;
pub mod cost {
    pub use r_engine_vm::cost::*;
    #[doc(hidden)]
    pub mod in_world;
    pub use in_world::*;
}
pub use r_engine_vm::data;
pub mod derived {
    pub use r_engine_engine::derived::*;
    #[doc(hidden)]
    pub mod in_world;
    #[allow(unused_imports)] pub(crate) use crate::derived::in_world::color_view;
    #[allow(unused_imports)] pub(crate) use crate::derived::in_world::shown_brick_color;
    #[allow(unused_imports)] pub(crate) use crate::instance as core;
    #[allow(unused_imports)] pub(crate) use crate::instance::in_world::raw_set;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::derived::in_base::brick_color3;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::derived::in_base::material_variant_physics;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::Reflection;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
}
pub mod dom {
    pub use r_engine_engine::dom::*;
    #[doc(hidden)]
    pub mod in_world;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
}
pub mod editable {
    pub use r_engine_engine::editable::*;
}
pub use r_engine_vm::env_track;
pub use r_engine_engine::emulator;
pub mod fetches {
    pub use r_engine_kinds::fetches::in_kinds;
}
pub use r_engine_engine::files;
pub mod gui {
    pub mod features {
        pub use r_engine_kinds::gui::features::in_kinds;
    }
    pub mod hit {
        pub use r_engine_kinds::gui::hit::in_kinds;
        pub mod world {
            pub use r_engine_kinds::gui::hit::world::in_kinds;
        }
    }
    pub use r_engine_engine::gui::in_engine;
    pub mod layers {
        pub use r_engine_kinds::gui::layers::in_kinds;
    }
    pub mod layout {
        pub use r_engine_engine::gui::layout::*;
        pub mod pages {
            pub use r_engine_kinds::gui::layout::pages::in_kinds;
        }
        pub mod pass {
            pub use r_engine_kinds::gui::layout::pass::in_kinds;
        }
    }
    pub mod num {
        pub use r_engine_kinds::gui::num::in_kinds;
    }
    pub mod path2d_layout {
        pub use r_engine_kinds::gui::path2d_layout::in_kinds;
    }
    pub mod rich_text {
        #[doc(hidden)]
        pub mod in_world;
        #[allow(unused_imports)] pub(crate) use crate::gui::rich_text::in_world::text_changed;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::K;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
    }
    pub use r_engine_engine::gui::styled;
    pub mod text {
        pub use r_engine_engine::gui::text::in_engine;
        pub use r_engine_engine::gui::text::in_engine::StudioText;
        pub use r_engine_engine::gui::text::in_engine::TextLayouter;
        pub use r_engine_kinds::gui::text::*;
    }
}
pub use r_engine_engine::hostcall;
pub use r_engine_kinds::in_base;
pub use r_engine_engine::in_engine;
pub mod instance {
    pub use r_engine_engine::instance::*;
    #[doc(hidden)]
    pub mod in_world;
    pub use crate::instance::in_world::notify_changed;
    #[allow(unused_imports)] pub(crate) use crate::instance::in_world::notify_changed_hooks;
    pub use crate::instance::in_world::raw_set;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::K;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::Reflection;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Hooks;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::instance::in_luacore::is_value_object;
}
pub mod launch {
    pub use r_engine_engine::launch::in_base;
    pub use r_engine_engine::launch::in_project;
}
pub mod loopback {
    pub mod bridge {
        pub use r_engine_engine::loopback::bridge::*;
    }
    pub use r_engine_engine::loopback::in_engine;
    pub use r_engine_kinds::loopback::in_kinds;
    pub mod lazy {
        pub use r_engine_engine::loopback::lazy::in_engine;
        pub use r_engine_kinds::loopback::lazy::in_kinds;
    }
    pub mod regions {
        pub use r_engine_kinds::loopback::regions::in_kinds;
    }
    pub mod remotes {
        pub use r_engine_engine::loopback::remotes::in_engine;
        pub use r_engine_kinds::loopback::remotes::in_kinds;
    }
    pub mod replicate {
        pub use r_engine_engine::loopback::replicate::in_engine;
        pub use r_engine_engine::loopback::replicate::streaming;
        pub use r_engine_kinds::loopback::replicate::in_kinds;
    }
    pub mod sendable {
        pub use r_engine_engine::loopback::sendable::in_engine;
        pub use r_engine_engine::loopback::sendable::in_engine::Making;
        pub use r_engine_kinds::loopback::sendable::*;
    }
    pub mod thread {
        pub use r_engine_engine::loopback::thread::*;
    }
    pub mod wire {
        pub use r_engine_kinds::loopback::wire::in_kinds;
    }
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
}
pub mod lua {
    pub use r_engine_engine::lua::*;
    pub mod types {
        pub use r_engine_engine::lua::types::*;
        pub use r_engine_kinds::lua::types::in_kinds::LSignal;
    }
}
pub mod luau_profile {
    pub use r_engine_vm::luau_profile::*;
    pub use r_engine_engine::luau_profile::in_engine;
    pub use r_engine_engine::luau_profile::in_engine::ApiCall;
    pub use r_engine_engine::luau_profile::in_engine::engine_step;
    pub use r_engine_engine::luau_profile::in_engine::install;
    pub use r_engine_engine::luau_profile::in_engine::install_server;
    pub use r_engine_engine::luau_profile::in_engine::mark_frames;
    pub use r_engine_engine::luau_profile::in_engine::set_phase;
}
pub use r_engine_engine::lune_json;
pub mod meshes_collision {
    pub use r_engine_engine::meshes_collision::in_engine;
    pub use r_engine_kinds::meshes_collision::*;
    pub use r_engine_physics::meshes_collision::in_physics;
    pub use r_engine_physics::meshes_collision::query;
    pub mod ray {
        pub use r_engine_physics::meshes_collision::ray::*;
    }
    pub mod saved {
        pub use r_engine_physics::meshes_collision::saved::*;
    }
    pub use r_engine_engine::meshes_collision::in_engine::Meshes;
    pub use r_engine_engine::meshes_collision::in_engine::mass;
    pub use r_engine_engine::meshes_collision::in_engine::receive;
    pub use r_engine_physics::meshes_collision::in_physics::apply;
    pub use r_engine_physics::meshes_collision::in_physics::binding;
    pub use r_engine_physics::meshes_collision::in_physics::colliders;
    pub use r_engine_physics::meshes_collision::in_physics::fidelity_name;
    pub use r_engine_physics::meshes_collision::in_physics::geometry;
    pub use r_engine_physics::meshes_collision::in_physics::ray_geometry;
}
pub use r_engine_vm::microprofile;
pub mod mount {
    pub use r_engine_engine::mount::in_engine;
    pub use r_engine_engine::mount::in_project;
}
pub mod output {
    pub use r_engine_vm::output::*;
    pub use r_engine_engine::output::in_engine;
    pub use r_engine_engine::output::in_engine::Output;
}
pub mod path2d {
    pub use r_engine_kinds::path2d::in_kinds;
}
pub mod player_scripts {
    pub use r_engine_kinds::player_scripts::in_kinds;
}
pub use r_engine_vm::profile;
pub mod profiler {
    pub use r_engine_engine::profiler::*;
    pub mod attribution {
        pub use r_engine_vm::profiler::attribution::*;
        pub use r_engine_engine::profiler::attribution::in_engine;
    }
    pub mod memory {
        pub use r_engine_vm::profiler::memory::*;
        pub use r_engine_engine::profiler::memory::in_engine;
        pub use r_engine_engine::profiler::memory::in_engine::resolver;
    }
    pub mod report {
        pub use r_engine_vm::profiler::report::in_base;
        pub use r_engine_kinds::profiler::report::in_kinds;
    }
}
pub mod project {
    pub use r_engine_engine::project::*;
}
pub mod record {
    pub mod encode {
        pub use r_engine_engine::record::encode::in_project;
    }
    pub use r_engine_engine::record::in_engine;
    pub mod run {
        pub use r_engine_kinds::record::run::in_kinds;
    }
}
pub mod reflection {
    pub use r_engine_vm::reflection::*;
    pub use r_engine_engine::reflection::in_engine;
}
pub use r_engine_engine::rojo;
pub mod scheduler {
    pub use r_engine_engine::scheduler::*;
    pub use r_engine_physics::scheduler::in_physics;
}
pub mod scripts {
    pub use r_engine_engine::scripts::*;
}
pub mod services {
    pub mod accessories {
        pub use r_engine_kinds::services::accessories::in_kinds;
    }
    pub mod audio {
        pub use r_engine_engine::services::audio::in_engine;
        pub use r_engine_kinds::services::audio::in_kinds;
    }
    #[doc(hidden)]
    pub mod body_colors;
    pub mod clock {
        pub use r_engine_kinds::services::clock::in_kinds;
    }
    pub mod collections {
        pub use r_engine_engine::services::collections::in_engine;
        #[doc(hidden)]
        pub mod in_world;
        #[allow(unused_imports)] pub(crate) use crate::services::collections::in_world::property_changed;
        #[allow(unused_imports)] pub(crate) use crate::services::query;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::K;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
    }
    pub mod context_actions {
        pub use r_engine_engine::services::context_actions::in_engine;
        pub use r_engine_kinds::services::context_actions::in_kinds;
    }
    pub mod core_settings {
        pub use r_engine_kinds::services::core_settings::in_kinds;
    }
    pub use r_engine_engine::services::in_engine;
    pub use r_engine_kinds::services::in_kinds;
    pub use r_engine_luacore::services::in_luacore;
    pub mod localization {
        pub use r_engine_engine::services::localization::in_engine;
        pub use r_engine_kinds::services::localization::in_kinds;
    }
    pub mod pathfinding {
        pub use r_engine_kinds::services::pathfinding::in_kinds;
    }
    pub mod physics {
        pub use r_engine_engine::services::physics::in_engine;
        pub use r_engine_kinds::services::physics::in_kinds;
        pub use r_engine_physics::services::physics::in_physics;
        #[doc(hidden)]
        pub mod in_world;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::services::physics::in_engine::Groups;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::services::physics::in_engine::query_mask;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::physics::in_kinds::Owner;
    }
    pub mod players {
        pub use r_engine_engine::services::players::in_engine;
        pub use r_engine_kinds::services::players::in_kinds;
    }
    pub mod query {
        pub use r_engine_kinds::services::query::in_kinds;
        #[doc(hidden)]
        pub mod in_world;
        #[allow(unused_imports)] pub(crate) use crate::services::query::in_world::may_match;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::query::in_kinds::ClassFilter;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::query::in_kinds::Selector;
    }
    pub mod reflection_data {
        pub use r_engine_vm::services::reflection_data::in_base;
        pub use r_engine_kinds::services::reflection_data::in_kinds;
    }
    pub mod settings {
        pub use r_engine_kinds::services::settings::in_kinds;
    }
    pub mod starting {
        pub use r_engine_kinds::services::starting::in_kinds;
        pub use r_engine_physics::services::starting::in_physics;
    }
    pub mod tools {
        pub use r_engine_engine::services::tools::in_engine;
        pub use r_engine_kinds::services::tools::in_kinds;
    }
    pub mod tween {
        pub use r_engine_kinds::services::tween::in_kinds;
    }
    pub mod video_frame {
        pub use r_engine_kinds::services::video_frame::in_kinds;
    }
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::Behaviors;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::MethodFn;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::find_service;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::getter;
}
pub mod signal {
    pub use r_engine_engine::signal::*;
}
pub use r_engine_vm::sort;
pub mod styles {
    pub mod cast {
        pub use r_engine_kinds::styles::cast::in_kinds;
    }
    pub mod codec {
        pub use r_engine_kinds::styles::codec::in_kinds;
    }
    pub use r_engine_engine::styles::in_engine;
    pub use r_engine_kinds::styles::in_kinds;
    #[doc(hidden)]
    pub mod in_world;
    pub mod pseudo {
        pub use r_engine_kinds::styles::pseudo::in_kinds;
    }
    pub mod query {
        pub use r_engine_engine::styles::query::*;
    }
    pub mod resolve {
        pub use r_engine_engine::styles::resolve::in_engine;
        pub use r_engine_kinds::styles::resolve::in_kinds;
    }
    pub mod selector {
        pub use r_engine_kinds::styles::selector::in_kinds;
    }
    pub mod transition {
        pub use r_engine_engine::styles::transition::*;
    }
    #[allow(unused_imports)] pub(crate) use crate::styles::in_world::before_changed;
    #[allow(unused_imports)] pub(crate) use crate::styles::in_world::gui_state_changing;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::Reflection;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Hooks;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::in_kinds::Names;
}
pub use r_engine_vm::testing;
pub use r_engine_vm::timing;
pub use r_engine_kinds::text_measure;
pub mod trace {
    pub use r_engine_engine::trace::*;
}
pub use r_engine_vm::value;
pub use r_engine_vm::vm_assert;
pub mod watchdog {
    pub use r_engine_vm::watchdog::*;
    pub use r_engine_engine::watchdog::in_engine;
    pub use r_engine_engine::watchdog::in_engine::ScriptTimeout;
    pub use r_engine_engine::watchdog::in_engine::enter;
    pub use r_engine_engine::watchdog::in_engine::point;
}
pub mod world;
#[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
#[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::ClassId;
#[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::K;
#[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
#[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::Reflection;
#[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Hooks;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
