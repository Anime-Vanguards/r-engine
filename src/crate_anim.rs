//! The crate r-engine-anim, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_vm::alloc;
pub mod animation;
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
    pub mod in_anim;
    pub use in_anim::*;
}
pub use r_engine_vm::data;
pub mod derived {
    pub use r_engine_engine::derived::*;
    #[doc(hidden)]
    pub mod in_anim;
    #[allow(unused_imports)] pub(crate) use crate::derived::in_anim::BODY_LIMBS;
    pub use crate::derived::in_anim::add_view;
    #[allow(unused_imports)] pub(crate) use crate::derived::in_anim::view_behaviours;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::Reflection;
    pub use r_engine_world::derived::in_world;
}
pub mod dom {
    pub use r_engine_engine::dom::*;
    pub use r_engine_world::dom::in_world;
}
pub mod editable {
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::editable::in_base::PIXEL_BYTES;
    pub use r_engine_engine::editable::*;
}
pub use r_engine_vm::env_track;
pub use r_engine_engine::emulator;
pub use r_engine_engine::fetches;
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
        pub use r_engine_world::gui::rich_text::in_world;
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
pub mod images;
#[doc(hidden)]
pub mod in_anim;
pub use r_engine_kinds::in_base;
pub use r_engine_engine::in_engine;
pub mod instance {
    pub use r_engine_engine::instance::*;
    pub use r_engine_world::instance::in_world;
    pub use r_engine_world::instance::in_world::notify_changed;
    pub use r_engine_world::instance::in_world::raw_set;
}
pub mod launch {
    pub use r_engine_engine::launch::in_base;
    pub use r_engine_engine::launch::in_project;
}
pub mod loopback {
    pub mod bridge {
        pub use r_engine_engine::loopback::bridge::*;
    }
    pub mod copier {
        #[doc(hidden)]
        pub use r_engine_script::loopback::copier::in_script as in_anim;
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
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::dom::flags;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_anim::track_changed;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::bridge::Msg;
        pub use r_engine_engine::loopback::replicate::in_engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::replicate::in_engine::Change;
        pub use r_engine_engine::loopback::replicate::streaming;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
        pub use r_engine_kinds::loopback::replicate::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::To;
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
        #[doc(hidden)]
        pub use r_engine_script::loopback::wire::in_script as in_anim;
        pub use r_engine_kinds::loopback::wire::in_kinds;
    }
    #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::in_engine::Endpoint;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
}
pub mod lua {
    pub use r_engine_engine::lua::*;
    pub mod actors {
        pub use r_engine_script::lua::actors::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub use crate::lua::actors::in_anim::install;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::Args;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::lua::vms::in_kinds::Vm;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Ret;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        #[allow(unused_imports)] pub(crate) use r_engine_script::lua::vms::vm_key;
    }
    pub mod arguments {
        pub use r_engine_luacore::lua::arguments::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub use r_engine_engine::lua::arguments::in_engine;
        pub use r_engine_engine::lua::arguments::in_engine::is_datatype;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::arguments::in_engine::null;
        pub use r_engine_kinds::lua::arguments::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::lua::arguments::in_kinds::copy_price;
        pub use r_engine_script::lua::arguments::in_script;
        pub use r_engine_script::lua::arguments::in_script::Signature;
        #[allow(unused_imports)] pub(crate) use r_engine_script::lua::arguments::in_script::cast_name;
        pub use r_engine_script::lua::arguments::in_script::signature;
        #[allow(unused_imports)] pub(crate) use r_engine_script::lua::arguments::in_script::whole;
    }
    pub use r_engine_script::lua::bindable;
    pub use r_engine_script::lua::builtins;
    pub mod cfunction {
        pub use r_engine_engine::lua::cfunction::in_engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::cfunction::in_engine::charge_error_work;
        pub use r_engine_luacore::lua::cfunction::in_luacore;
    }
    pub mod convert {
        pub use r_engine_engine::lua::convert::*;
        #[doc(hidden)]
        pub use r_engine_script::lua::convert::in_script as in_anim;
        pub use r_engine_script::lua::convert::to_lua;
    }
    pub mod curve_keys {
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::lua::curve_keys::in_anim::LRotationCurveKey;
        #[allow(unused_imports)] pub(crate) use crate::world::frame;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::Args;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::lock_metatable;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        pub use r_engine_script::lua::curve_keys::in_script;
        #[allow(unused_imports)] pub(crate) use r_engine_script::lua::curve_keys::in_script::mode_of;
        #[allow(unused_imports)] pub(crate) use r_engine_script::lua::curve_keys::in_script::number_of;
    }
    pub mod float_mode {
        pub use r_engine_script::lua::float_mode::*;
    }
    pub mod globals {
        pub use r_engine_engine::lua::globals::in_engine;
        pub use r_engine_kinds::lua::globals::in_kinds;
        pub use r_engine_script::lua::globals::in_script;
    }
    pub mod instance {
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::lua::convert;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        pub use r_engine_luacore::lua::instance::in_luacore;
        #[allow(unused_imports)] pub(crate) use r_engine_world::instance::in_world::set_property;
    }
    pub use r_engine_script::lua::leaks;
    pub use r_engine_script::lua::light_keys;
    pub mod listed_members {
        pub use r_engine_script::lua::listed_members::in_script;
    }
    pub use r_engine_script::lua::loading;
    pub mod modules {
        pub use r_engine_script::lua::modules::*;
        pub mod store {
            pub use r_engine_kinds::lua::modules::store::*;
            pub use r_engine_script::lua::modules::store::in_script;
            pub use r_engine_script::lua::modules::store::in_script::bjson_to_json;
            pub use r_engine_script::lua::modules::store::in_script::bjson_to_lua;
            pub use r_engine_script::lua::modules::store::in_script::derived_store;
            pub use r_engine_script::lua::modules::store::in_script::flush_all_now;
            pub use r_engine_script::lua::modules::store::in_script::for_engine;
            pub use r_engine_script::lua::modules::store::in_script::set_deferred_flush;
            pub use r_engine_script::lua::modules::store::in_script::set_suppress_per_run_flush;
        }
    }
    pub use r_engine_script::lua::normalize;
    pub mod refs {
        pub use r_engine_engine::lua::refs::in_engine;
        pub use r_engine_engine::lua::refs::in_engine::admit;
        pub use r_engine_engine::lua::refs::in_engine::at_capacity;
        pub use r_engine_luacore::lua::refs::*;
    }
    pub use r_engine_script::lua::secret;
    pub mod shared_table {
        #[doc(hidden)]
        pub use r_engine_script::lua::shared_table::in_script as in_anim;
    }
    pub use r_engine_script::lua::sides;
    pub mod stand_ins {
        pub use r_engine_engine::lua::stand_ins::*;
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        pub use crate::lua::stand_ins::in_anim::StandInInAnim;
        #[allow(unused_imports)] pub(crate) use crate::lua::stand_ins::in_anim::answer;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        pub use r_engine_script::lua::stand_ins::in_script;
        pub use r_engine_script::lua::stand_ins::in_script::AT_ONCE;
        pub use r_engine_script::lua::stand_ins::in_script::SWITCHED_OFF;
        pub use r_engine_script::lua::stand_ins::in_script::StandInInScript;
        #[allow(unused_imports)] pub(crate) use r_engine_script::lua::stand_ins::in_script::connection;
    }
    pub mod stubs {
        pub use r_engine_kinds::lua::stubs::in_kinds;
    }
    pub use r_engine_script::lua::thread_safety;
    pub mod types {
        pub use r_engine_script::lua::types::*;
    }
    pub mod users {
        pub use r_engine_script::lua::users::*;
    }
    pub use r_engine_script::lua::vector_methods;
    pub mod vms {
        pub use r_engine_script::lua::vms::*;
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::lua::vms::in_anim::value_crossed;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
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
pub mod meshes;
pub mod meshes_collision {
    pub use r_engine_kinds::meshes_collision::*;
    #[doc(hidden)]
    pub mod in_anim;
    pub use r_engine_engine::meshes_collision::in_engine;
    pub use r_engine_physics::meshes_collision::in_physics;
    pub use r_engine_physics::meshes_collision::query;
    pub mod ray {
        pub use r_engine_physics::meshes_collision::ray::*;
    }
    pub mod saved {
        pub use r_engine_physics::meshes_collision::saved::*;
    }
    #[allow(unused_imports)] pub(crate) use crate::meshes_collision::in_anim::created;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
    pub use r_engine_engine::meshes_collision::in_engine::Meshes;
    pub use r_engine_engine::meshes_collision::in_engine::mass;
    pub use r_engine_engine::meshes_collision::in_engine::receive;
    pub use r_engine_physics::meshes_collision::in_physics::apply;
    pub use r_engine_physics::meshes_collision::in_physics::binding;
    pub use r_engine_physics::meshes_collision::in_physics::colliders;
    #[allow(unused_imports)] pub(crate) use r_engine_physics::meshes_collision::in_physics::created_from;
    pub use r_engine_physics::meshes_collision::in_physics::fidelity_name;
    pub use r_engine_physics::meshes_collision::in_physics::geometry;
    #[allow(unused_imports)] pub(crate) use r_engine_physics::meshes_collision::in_physics::install;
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
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::player_scripts::in_kinds::install;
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
    pub(crate) use r_engine_engine::project::in_engine::warn_notes;
    pub use r_engine_engine::project::*;
    #[cfg(feature = "bundles")]
    pub mod model_assets {
        pub use r_engine_engine::project::model_assets::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub use in_anim::{fetching_asset, load_asset};
        pub(crate) use in_engine::{asset_file, plan_downloaded};
    }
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
    #[doc(hidden)]
    pub mod in_anim;
    #[allow(unused_imports)] pub(crate) use crate::scheduler::in_anim::child_answers;
    #[allow(unused_imports)] pub(crate) use crate::scheduler::in_anim::job_args;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    pub use r_engine_physics::scheduler::in_physics;
    pub use r_engine_script::scheduler::in_script;
    pub use r_engine_script::scheduler::in_script::use_recorded_clock;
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
    pub use r_engine_world::services::body_colors;
    pub mod clock {
        pub use r_engine_kinds::services::clock::in_kinds;
    }
    pub mod collections {
        pub use r_engine_engine::services::collections::in_engine;
        pub use r_engine_world::services::collections::in_world;
    }
    pub mod context_actions {
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        pub use r_engine_engine::services::context_actions::in_engine;
        pub use r_engine_kinds::services::context_actions::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        #[allow(unused_imports)] pub(crate) use r_engine_script::world::camera::in_script::cast_name;
    }
    pub mod core_settings {
        pub use r_engine_kinds::services::core_settings::in_kinds;
    }
    #[doc(hidden)]
    pub mod in_anim;
    pub use r_engine_engine::services::in_engine;
    pub use r_engine_kinds::services::in_kinds;
    pub use r_engine_luacore::services::in_luacore;
    pub use r_engine_script::services::in_script;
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
        pub use r_engine_world::services::physics::in_world;
    }
    pub mod players {
        pub use r_engine_engine::services::players::in_engine;
        pub use r_engine_kinds::services::players::in_kinds;
    }
    pub mod query {
        pub use r_engine_kinds::services::query::in_kinds;
        pub use r_engine_world::services::query::in_world;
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
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::lua::convert;
        #[allow(unused_imports)] pub(crate) use crate::services::tween::in_anim::cast_name;
        #[allow(unused_imports)] pub(crate) use crate::services::tween::in_anim::enum_arg;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::EnumItemId;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::typeof_value;
        pub use r_engine_kinds::services::tween::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
    }
    pub mod video_frame {
        pub use r_engine_kinds::services::video_frame::in_kinds;
    }
    #[allow(unused_imports)] pub(crate) use crate::services::in_anim::FIRST;
    #[allow(unused_imports)] pub(crate) use crate::services::in_anim::method;
    #[allow(unused_imports)] pub(crate) use crate::services::in_anim::strings;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::Args;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::Behaviors;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::MethodFn;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::getter;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::in_data_model;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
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
    pub use r_engine_world::styles::in_world;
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
pub mod world {
    pub use r_engine_world::world::*;
    pub mod broadphase {
        pub use r_engine_physics::world::broadphase::*;
    }
    pub mod camera {
        pub use r_engine_world::world::camera::*;
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::world::camera::in_anim::install_methods;
        #[allow(unused_imports)] pub(crate) use crate::world::frame;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::values;
        #[allow(unused_imports)] pub(crate) use r_engine_physics::world::camera::in_physics::float_argument;
        #[allow(unused_imports)] pub(crate) use r_engine_script::world::camera::in_script::cast_name;
    }
    pub mod camera_moves {
        pub use r_engine_world::world::camera_moves::*;
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        #[allow(unused_imports)] pub(crate) use crate::world::camera;
        #[allow(unused_imports)] pub(crate) use crate::world::camera_moves::in_anim::install_aliases;
        #[allow(unused_imports)] pub(crate) use crate::world::frame;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    }
    pub mod character_mood {
        pub use r_engine_engine::world::character_mood::in_engine;
        pub use r_engine_kinds::world::character_mood::in_kinds;
        pub use r_engine_world::world::character_mood::in_world;
        #[allow(unused_imports)] pub(crate) use r_engine_world::world::character_mood::in_world::is_default;
    }
    pub mod convex {
        pub use r_engine_kinds::world::convex::in_kinds;
        pub use r_engine_kinds::world::convex::in_kinds::sweep_sphere_triangle;
        pub use r_engine_solver::world::convex::*;
    }
    pub mod default_listener {
        pub use r_engine_kinds::world::default_listener::in_kinds;
        pub use r_engine_world::world::default_listener::in_world;
    }
    pub mod gravity {
        pub use r_engine_kinds::world::gravity::compound;
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::world::frame;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_anim::assembly_centre;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_anim::assembly_motion_at;
        #[allow(unused_imports)] pub(crate) use crate::world::joints;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        pub use r_engine_engine::world::gravity::in_engine;
        pub use r_engine_kinds::world::gravity::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::Setup;
        pub use r_engine_physics::world::gravity::in_physics;
        pub use r_engine_solver::world::gravity::in_solver;
        pub use r_engine_world::world::gravity::in_world;
        #[allow(unused_imports)] pub(crate) use r_engine_world::world::gravity::in_world::part_point;
    }
    pub mod humanoid {
        pub use r_engine_engine::world::humanoid::in_engine;
        pub use r_engine_kinds::world::humanoid::in_kinds;
    }
    #[doc(hidden)]
    pub mod in_anim;
    pub mod joints {
        pub use r_engine_physics::world::joints::*;
        pub use r_engine_world::world::joints::in_world;
        pub mod listed {
            pub use r_engine_engine::world::joints::listed::*;
            pub use r_engine_physics::world::joints::listed::in_physics;
        }
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::world_root;
        pub use r_engine_world::world::joints::in_world::install;
        pub use r_engine_world::world::joints::in_world::move_alone;
        pub use r_engine_world::world::joints::in_world::property_changed;
        pub use r_engine_world::world::joints::in_world::reparented;
    }
    pub mod mouse {
        pub use r_engine_world::world::mouse::*;
        #[doc(hidden)]
        pub mod in_anim;
        pub use crate::world::mouse::in_anim::install;
        #[allow(unused_imports)] pub(crate) use crate::world::query;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::instance_value;
    }
    pub mod ownership {
        pub use r_engine_engine::world::ownership::in_engine;
        pub use r_engine_kinds::world::ownership::in_kinds;
    }
    pub mod part_sensor {
        pub use r_engine_world::world::part_sensor::*;
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::world::part_sensor::in_anim::install;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::part_sensor::in_engine::Names;
    }
    pub mod parts {
        pub use r_engine_world::world::parts::*;
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::world::frame;
        #[allow(unused_imports)] pub(crate) use crate::world::parts::in_anim::vector_value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Ret;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::values;
    }
    pub mod physics {
        pub use r_engine_engine::world::physics::*;
        pub mod body {
            pub use r_engine_engine::world::physics::body::in_engine;
            pub use r_engine_engine::world::physics::body::in_engine::BodiesInEngine;
            pub use r_engine_engine::world::physics::body::in_engine::MeshFloorInEngine;
            pub use r_engine_solver::world::physics::body::*;
        }
        pub mod constraints;
        pub mod controllers {
            pub use r_engine_engine::world::physics::controllers::in_engine;
            pub use r_engine_kinds::world::physics::controllers::in_kinds;
        }
        pub mod endpoint {
            pub use r_engine_engine::world::physics::endpoint::in_engine;
            pub use r_engine_solver::world::physics::endpoint::*;
        }
        pub mod events {
            pub use r_engine_engine::world::physics::events::in_engine;
            pub use r_engine_kinds::world::physics::events::in_kinds;
            pub use r_engine_physics::world::physics::events::in_physics;
            pub mod reports {
                pub use r_engine_engine::world::physics::events::reports::in_engine;
                pub use r_engine_kinds::world::physics::events::reports::in_kinds;
            }
        }
        pub mod humanoid {
            pub mod activity {
                pub use r_engine_engine::world::physics::humanoid::activity::*;
            }
            pub mod climb {
                pub use r_engine_kinds::world::physics::humanoid::climb::in_kinds;
            }
            pub mod floor {
                pub use r_engine_engine::world::physics::humanoid::floor::in_engine;
                pub use r_engine_kinds::world::physics::humanoid::floor::in_kinds;
            }
            pub use r_engine_engine::world::physics::humanoid::in_engine;
            pub use r_engine_kinds::world::physics::humanoid::in_kinds;
            pub use r_engine_kinds::world::physics::humanoid::motion;
            pub mod scale {
                pub use r_engine_kinds::world::physics::humanoid::scale::in_kinds;
            }
            pub mod seat {
                pub use r_engine_kinds::world::physics::humanoid::seat::in_kinds;
            }
            pub use r_engine_kinds::world::physics::humanoid::steady;
            pub mod translation {
                pub use r_engine_engine::world::physics::humanoid::translation::*;
            }
            pub mod walk {
                pub mod flight {
                    pub use r_engine_engine::world::physics::humanoid::walk::flight::*;
                }
                pub use r_engine_engine::world::physics::humanoid::walk::in_engine;
                pub use r_engine_kinds::world::physics::humanoid::walk::in_kinds;
                pub mod mixed {
                    pub use r_engine_engine::world::physics::humanoid::walk::mixed::in_engine;
                    pub use r_engine_kinds::world::physics::humanoid::walk::mixed::in_kinds;
                }
                pub mod slice {
                    pub use r_engine_engine::world::physics::humanoid::walk::slice::*;
                }
                pub use r_engine_kinds::world::physics::humanoid::walk::tick;
            }
        }
        pub use r_engine_physics::world::physics::in_physics;
        pub mod rows {
            pub use r_engine_engine::world::physics::rows::in_engine;
            pub use r_engine_engine::world::physics::rows::in_engine::Source;
            pub use r_engine_engine::world::physics::rows::in_engine::Sources;
            pub use r_engine_engine::world::physics::rows::in_engine::Step;
            pub use r_engine_engine::world::physics::rows::in_engine::register;
            pub use r_engine_engine::world::physics::rows::in_engine::release_endpoint;
            pub use r_engine_engine::world::physics::rows::in_engine::retain_endpoint;
            pub use r_engine_engine::world::physics::rows::in_engine::retained_parts_at_root;
            pub use r_engine_engine::world::physics::rows::in_engine::wake;
            pub use r_engine_solver::world::physics::rows::*;
        }
        pub mod skateboard {
            pub use r_engine_engine::world::physics::skateboard::in_engine;
            pub use r_engine_engine::world::physics::skateboard::in_engine::BoardInEngine;
            pub use r_engine_kinds::world::physics::skateboard::in_kinds;
            pub use r_engine_kinds::world::physics::skateboard::in_kinds::Names;
            pub use r_engine_solver::world::physics::skateboard::*;
        }
        pub mod summaries {
            pub use r_engine_engine::world::physics::summaries::in_engine;
            pub use r_engine_kinds::world::physics::summaries::in_kinds;
        }
        pub mod terrain {
            pub use r_engine_engine::world::physics::terrain::*;
            pub use r_engine_world::world::physics::terrain::in_world;
            pub use r_engine_world::world::physics::terrain::in_world::GroundInWorld;
        }
    }
    pub mod query {
        pub use r_engine_physics::world::query::*;
    }
    pub mod terrain {
        pub use r_engine_kinds::world::terrain::*;
    }
    pub mod terrain_cells {
        pub use r_engine_world::world::terrain_cells::*;
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::world::terrain;
        pub use crate::world::terrain_cells::in_anim::install;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::terrain::CELL;
    }
    pub mod terrain_colors {
        pub use r_engine_world::world::terrain_colors::*;
        #[doc(hidden)]
        pub mod in_anim;
        #[allow(unused_imports)] pub(crate) use crate::lua::convert;
        pub use crate::world::terrain_colors::in_anim::install;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    }
    pub mod terrain_saved {
        pub use r_engine_world::world::terrain_saved::*;
    }
    pub mod terrain_surface {
        pub use r_engine_physics::world::terrain_surface::*;
        pub use r_engine_world::world::terrain_surface::in_world;
        pub use r_engine_world::world::terrain_surface::in_world::centre;
        pub use r_engine_world::world::terrain_surface::in_world::faces;
    }
    pub mod wireframe {
        pub use r_engine_kinds::world::wireframe::*;
        pub use r_engine_world::world::wireframe::in_world;
        pub use r_engine_world::world::wireframe::in_world::encoded;
    }
    #[allow(unused_imports)] pub(crate) use crate::instance as core;
    #[allow(unused_imports)] pub(crate) use crate::lua::convert;
    #[allow(unused_imports)] pub(crate) use crate::world::in_anim::bone_member;
    #[allow(unused_imports)] pub(crate) use crate::world::in_anim::cframe_view;
    #[allow(unused_imports)] pub(crate) use crate::world::in_anim::turned_view;
    #[allow(unused_imports)] pub(crate) use crate::world::in_anim::grip_view;
    #[allow(unused_imports)] pub(crate) use crate::world::in_anim::world_member;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Value;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::MethodFn;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::world::in_engine::hung_from;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::world::in_engine::name;
}
#[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
#[allow(unused_imports)] pub(crate) use r_engine_vm::in_base::Extension;
#[allow(unused_imports)] pub(crate) use r_engine_vm::in_base::RunContext;
#[allow(unused_imports)] pub(crate) use r_engine_vm::in_base::ScriptError;
#[allow(unused_imports)] pub(crate) use r_engine_vm::in_base::is_standalone;
#[allow(unused_imports)] pub(crate) use r_engine_vm::in_base::state_dir;
#[allow(unused_imports)] pub(crate) use r_engine_vm::in_base::try_state_dir;
#[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::ClassId;
#[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::K;
#[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
#[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::Reflection;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Hooks;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
