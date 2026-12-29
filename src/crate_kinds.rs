//! The crate r-engine-kinds, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_base::alloc;
pub mod animation {
    #[doc(hidden)]
    pub mod in_kinds;
    #[allow(unused_imports)] pub(crate) use crate::animation::in_kinds::TrackMsg;
    #[allow(unused_imports)] pub(crate) use crate::animation::in_kinds::TrackOp;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
}
pub mod boot_pack;
pub use r_engine_base::boundary;
pub mod census {
    pub use r_engine_base::census::in_base;
    #[doc(hidden)]
    pub mod in_kinds;
}
pub use r_engine_base::client_profile;
pub use r_engine_base::content_id;
pub use r_engine_base::cost;
pub use r_engine_base::data;
pub mod derived {
    pub use r_engine_base::derived::in_base;
    #[allow(unused_imports)] pub(crate) use r_engine_base::derived::in_base::VariantNames;
}
pub mod dom {
    pub use r_engine_base::dom::flags;
    pub use r_engine_base::dom::in_base;
    pub mod published {
        pub use r_engine_base::dom::published::in_base;
    }
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::ScriptSource;
}
pub mod editable {
    pub use r_engine_base::editable::in_base;
}
pub use r_engine_base::env_track;
pub mod fetches {
    #[doc(hidden)]
    pub mod in_kinds;
}
pub use r_engine_base::files;
pub mod gui {
    pub mod features {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::gui::features::in_kinds::Features;
    }
    pub mod hit {
        #[doc(hidden)]
        pub mod in_kinds;
        pub mod world {
            #[doc(hidden)]
            pub mod in_kinds;
            #[allow(unused_imports)] pub(crate) use crate::gui::hit::world::in_kinds::Ids;
            #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
            #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
            #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        }
        #[allow(unused_imports)] pub(crate) use crate::gui::layout::record::Transform;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    }
    pub mod layers {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod layout {
        pub mod ids;
        #[doc(hidden)]
        pub mod in_kinds;
        pub mod pages {
            #[doc(hidden)]
            pub mod in_kinds;
            #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        }
        pub mod pass {
            #[doc(hidden)]
            pub mod in_kinds;
            #[allow(unused_imports)] pub(crate) use crate::gui::layout::pass::in_kinds::Resolved;
        }
        pub mod record;
        #[allow(unused_imports)] pub(crate) use crate::gui::layout::record::TextInfo;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod num {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::gui::num::in_kinds::f32r;
        #[allow(unused_imports)] pub(crate) use crate::gui::num::in_kinds::lmax;
        #[allow(unused_imports)] pub(crate) use crate::gui::num::in_kinds::next_f32;
    }
    pub mod path2d_layout {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::path2d::in_kinds::Frame;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod rich_text {
        #[doc(hidden)]
        pub mod in_kinds;
    }
    pub mod text;
}
pub use r_engine_base::hostcall;
pub use r_engine_base::in_base;
pub mod instance {
    pub use r_engine_base::instance::in_base;
    #[doc(hidden)]
    pub mod in_kinds;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    pub use r_engine_luacore::instance::in_luacore;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::instance::in_luacore::CopyStep;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::instance::in_luacore::NEW_PERMITS;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::instance::in_luacore::NEW_REFUSALS;
}
pub mod launch {
    pub use r_engine_base::launch::in_base;
    pub use r_engine_project::launch::in_project;
}
pub mod loopback {
    pub mod bridge {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::loopback::in_kinds::Side;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    }
    #[doc(hidden)]
    pub mod in_kinds;
    pub mod lazy {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod regions {
        #[doc(hidden)]
        pub mod in_kinds;
    }
    pub mod remotes {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::loopback::remotes::in_kinds::LOOPBACK;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    }
    pub mod replicate {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    }
    #[doc(hidden)]
    pub mod sendable;
    pub mod thread {
        #[doc(hidden)]
        pub mod in_kinds;
    }
    pub mod wire {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::loopback::wire::in_kinds::Key;
        #[allow(unused_imports)] pub(crate) use crate::loopback::wire::in_kinds::Wire;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    }
}
pub mod lua {
    pub mod actors {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::lua::actors::in_kinds::Parallel;
        #[allow(unused_imports)] pub(crate) use r_engine_base::signal::in_base::ConnectionId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    }
    pub mod arguments {
        pub use r_engine_luacore::lua::arguments::*;
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::lua::arguments::in_kinds::copy_price;
    }
    pub mod bindable {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::lua::bindable::in_kinds::Sent;
    }
    pub mod capabilities {
        pub use r_engine_luacore::lua::capabilities::in_luacore;
    }
    pub mod cfunction {
        pub use r_engine_luacore::lua::cfunction::in_luacore;
    }
    pub mod convert {
        pub use r_engine_luacore::lua::convert::in_luacore;
    }
    pub mod float_mode {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::lua::float_mode::in_kinds::COMPILE_FLUSH;
        #[allow(unused_imports)] pub(crate) use crate::lua::float_mode::in_kinds::supported;
        pub use r_engine_project::lua::float_mode::in_project;
    }
    pub mod globals {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::lua::globals::in_kinds::PRELUDE;
        #[allow(unused_imports)] pub(crate) use crate::lua::globals::in_kinds::VECTOR3;
    }
    pub mod holders {
        pub use r_engine_luacore::lua::holders::in_luacore;
    }
    pub use r_engine_base::lua::in_base;
    pub use r_engine_luacore::lua::in_luacore;
    pub mod instance {
        pub use r_engine_luacore::lua::instance::in_luacore;
    }
    pub mod modules {
        pub mod aliases {
            #[doc(hidden)]
            pub mod in_kinds;
            #[allow(unused_imports)] pub(crate) use crate::lua::modules::aliases::in_kinds::AliasTable;
        }
        pub use r_engine_base::lua::modules::in_base;
        #[doc(hidden)]
        pub mod in_kinds;
        pub use r_engine_project::lua::modules::in_project;
        pub mod store;
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_kinds::ENGINE_COMPILER_OPTIONS_DESCRIPTOR;
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_kinds::FIELD_GLOBALS;
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_kinds::RecordKey;
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_kinds::compiler;
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_kinds::engine_compiler;
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_kinds::engine_compiler_digest;
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_kinds::engine_luau_sources;
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_kinds::loadmodule_compiler;
        #[allow(unused_imports)] pub(crate) use crate::lua::vms::in_kinds::Vm;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_project::lua::modules::in_project::is_batch_frozen;
        #[allow(unused_imports)] pub(crate) use r_engine_project::lua::modules::store::in_project::StoredBytes;
        #[allow(unused_imports)] pub(crate) use rayon::prelude::*;
    }
    pub mod raw {
        pub use r_engine_base::lua::raw::in_base;
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        pub use r_engine_luacore::lua::raw::in_luacore;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::Moved;
    }
    pub use r_engine_luacore::lua::refs;
    pub mod stubs {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::lua::stubs::in_kinds::RIGS_SOURCE;
        #[allow(unused_imports)] pub(crate) use crate::lua::stubs::in_kinds::SERVER;
        #[allow(unused_imports)] pub(crate) use crate::lua::stubs::in_kinds::SERVICES;
    }
    pub mod types {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::lua::types::in_kinds::RandomState;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::EnumItemId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::signal::in_base::SignalId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::FontValue;
    }
    pub mod users {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::lua::users::in_kinds::LUser;
    }
    pub mod vms {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::lua::vms::in_kinds::Vm;
        pub use r_engine_luacore::lua::vms::in_luacore;
    }
}
pub use r_engine_base::luau_profile;
pub use r_engine_base::lune_json;
pub mod meshes_collision;
pub use r_engine_base::microprofile;
pub mod mount {
    pub use r_engine_project::mount::in_project;
}
pub use r_engine_base::output;
pub mod path2d {
    #[doc(hidden)]
    pub mod in_kinds;
}
pub mod player_scripts {
    #[doc(hidden)]
    pub mod in_kinds;
    #[allow(unused_imports)] pub(crate) use crate::player_scripts::in_kinds::install;
}
pub use r_engine_base::profile;
pub mod profiler {
    pub use r_engine_base::profiler::attribution;
    pub use r_engine_base::profiler::caches;
    pub use r_engine_base::profiler::cpu;
    pub use r_engine_base::profiler::hw;
    pub use r_engine_base::profiler::in_base;
    pub use r_engine_base::profiler::memory;
    pub use r_engine_base::profiler::prices;
    pub mod report {
        pub use r_engine_base::profiler::report::in_base;
        #[doc(hidden)]
        pub mod in_kinds;
    }
    pub use r_engine_base::profiler::stats;
    pub use r_engine_base::profiler::time;
    pub use r_engine_base::profiler::vm;
}
pub mod project {
    pub use r_engine_project::project::*;
    #[doc(hidden)]
    pub mod in_kinds;
    pub mod plan {
        pub use r_engine_project::project::plan::codec;
        pub use r_engine_project::project::plan::in_project;
        pub use r_engine_project::project::plan::store;
        #[allow(unused_imports)] pub(crate) use r_engine_project::project::plan::store::Mapping;
    }
    pub use crate::project::in_kinds::SPARE_ROOT_LISTINGS;
}
pub mod record {
    pub mod encode {
        pub use r_engine_project::record::encode::in_project;
    }
    pub mod run {
        #[doc(hidden)]
        pub mod in_kinds;
    }
}
pub use r_engine_base::reflection;
pub use r_engine_project::rojo;
pub mod scheduler {
    pub use r_engine_base::scheduler::in_base;
    #[doc(hidden)]
    pub mod in_kinds;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::HourPin;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::Job;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::pin_hour;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::pinned_hour;
    pub use r_engine_luacore::scheduler::in_luacore;
}
pub mod scripts {
    pub use r_engine_luacore::scripts::in_luacore;
}
pub mod services {
    pub mod accessories {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    }
    pub mod audio {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    }
    pub mod body_colors {
        pub use r_engine_project::services::body_colors::in_project;
    }
    pub mod clock {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    }
    pub mod context_actions {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::EnumItemId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    }
    pub mod core_settings {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::services::core_settings::in_kinds::ChatSetting;
    }
    #[doc(hidden)]
    pub mod in_kinds;
    pub use r_engine_luacore::services::in_luacore;
    pub mod localization {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    }
    pub mod pathfinding {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::world::navigation::in_kinds::Agent;
        #[allow(unused_imports)] pub(crate) use crate::world::navigation::in_kinds::Waypoint;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod physics {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod players {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    }
    pub mod query {
        #[doc(hidden)]
        pub mod in_kinds;
    }
    pub mod reflection_data {
        pub use r_engine_base::services::reflection_data::in_base;
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::services::reflection_data::in_kinds::first_lacking;
        #[allow(unused_imports)] pub(crate) use r_engine_base::services::reflection_data::in_base::CAPABILITY_ORDER;
        #[allow(unused_imports)] pub(crate) use r_engine_base::services::reflection_data::in_base::Caps;
        #[allow(unused_imports)] pub(crate) use r_engine_base::services::reflection_data::in_base::caps_of;
    }
    pub mod settings {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    }
    pub mod starting {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod tools {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
    }
    pub mod tween {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::services::tween::in_kinds::ease;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::EnumItemId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::f32r;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    }
    pub mod video_frame {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
        #[allow(unused_imports)] pub(crate) use r_engine_base::video_info::VideoInfo;
    }
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
}
pub mod signal {
    pub use r_engine_base::signal::in_base;
    #[allow(unused_imports)] pub(crate) use r_engine_base::signal::in_base::SignalId;
}
pub mod sort {
    pub use r_engine_base::sort::*;
    #[allow(unused_imports)] pub(crate) use r_engine_base::sort::order::by;
}
pub use r_engine_base::sound_length;
pub use r_engine_base::sound_wave;
pub mod styles {
    pub mod cast {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    }
    pub mod codec {
        #[doc(hidden)]
        pub mod in_kinds;
    }
    #[doc(hidden)]
    pub mod in_kinds;
    pub mod pseudo {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    }
    pub mod query {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    }
    pub mod resolve {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::styles::pseudo::in_kinds::Pseudo;
        #[allow(unused_imports)] pub(crate) use crate::styles::selector::in_kinds::Group;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    }
    pub mod selector {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    }
    pub mod transition {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::f32r;
    }
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::EnumItemId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
}
pub use r_engine_base::testing;
pub mod text_measure;
pub use r_engine_base::timing;
pub mod trace {
    pub use r_engine_base::trace::in_base;
}
pub use r_engine_base::value;
pub use r_engine_base::video_info;
pub use r_engine_base::vm_assert;
pub use r_engine_base::watchdog;
pub mod world {
    pub mod aero;
    pub mod broadphase {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_solver::world::grid::Filing;
    }
    pub mod camera {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    }
    pub mod camera_moves {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::world::camera_moves::in_kinds::Tween;
    }
    pub mod character_mood {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod character_sounds {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod convex {
        pub use r_engine_solver::world::convex::*;
        #[doc(hidden)]
        pub mod in_kinds;
        pub use crate::world::convex::in_kinds::sweep_sphere_triangle;
        #[allow(unused_imports)] pub(crate) use glam::DVec3;
    }
    pub mod default_listener {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod frame {
        pub use r_engine_base::world::frame::in_base;
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::world::frame::in_kinds::affine_of;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_base::world::frame::in_base::from_affine;
        pub use r_engine_project::world::frame::in_project;
    }
    pub mod gravity {
        pub mod compound;
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_kinds::flight_steps;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::EnumItemId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        pub use r_engine_solver::world::gravity::in_solver;
        #[allow(unused_imports)] pub(crate) use r_engine_solver::world::gravity::in_solver::Body;
        #[allow(unused_imports)] pub(crate) use r_engine_solver::world::gravity::in_solver::FlightDrift;
        #[allow(unused_imports)] pub(crate) use r_engine_solver::world::gravity::in_solver::Motion;
        #[allow(unused_imports)] pub(crate) use r_engine_solver::world::gravity::in_solver::finite_inverse_inertia;
        #[allow(unused_imports)] pub(crate) use r_engine_solver::world::gravity::in_solver::gravity_delta;
    }
    pub use r_engine_solver::world::grid;
    pub mod humanoid {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    #[doc(hidden)]
    pub mod in_kinds;
    pub mod interact {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::EnumItemId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    }
    pub mod joints {
        #[doc(hidden)]
        pub mod in_kinds;
        pub mod listed {
            #[doc(hidden)]
            pub mod in_kinds;
            #[allow(unused_imports)] pub(crate) use crate::world::joints::listed::in_kinds::Ends;
            #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
            #[allow(unused_imports)] pub(crate) use rustc_hash::FxHashMap;
        }
        /// What a property written to a part means to its kept component ([`Joints::watch`])
        #[doc(hidden)]
        pub mod watch;
        #[allow(unused_imports)] pub(crate) use crate::world::frame;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_kinds::SiblingOrder;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_kinds::step;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    }
    pub mod navigation {
        #[doc(hidden)]
        pub mod in_kinds;
    }
    pub mod ownership {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    }
    pub mod part_sensor {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use glam::Affine3A;
        #[allow(unused_imports)] pub(crate) use glam::Vec3;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod physics {
        pub use r_engine_solver::world::physics::body;
        pub mod broad {
            pub use r_engine_solver::world::physics::broad::in_solver;
        }
        pub use r_engine_solver::world::physics::collide;
        pub mod constraints {
            pub mod animation {
                pub use r_engine_solver::world::physics::constraints::animation::in_solver;
            }
            pub mod articulated {
                pub use r_engine_solver::world::physics::constraints::articulated::in_solver;
            }
            pub mod cylindrical {
                pub use r_engine_solver::world::physics::constraints::cylindrical::in_solver;
            }
            pub mod distance {
                pub use r_engine_solver::world::physics::constraints::distance::in_solver;
            }
            pub mod drive {
                pub use r_engine_solver::world::physics::constraints::drive::in_solver;
            }
            pub mod geometry {
                pub use r_engine_solver::world::physics::constraints::geometry::in_solver;
            }
            pub mod inputs {
                pub use r_engine_solver::world::physics::constraints::inputs::in_solver;
            }
            pub use r_engine_solver::world::physics::constraints::pivot_pairs;
            pub mod torsion {
                pub use r_engine_solver::world::physics::constraints::torsion::in_solver;
            }
        }
        pub use r_engine_solver::world::physics::contact;
        pub mod controllers {
            #[doc(hidden)]
            pub mod in_kinds;
        }
        pub use r_engine_solver::world::physics::endpoint;
        pub mod events {
            #[doc(hidden)]
            pub mod in_kinds;
            pub mod reports {
                #[doc(hidden)]
                pub mod in_kinds;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::events::in_kinds::PartPair;
                #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
            }
            #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
            #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        }
        pub mod humanoid {
            pub mod activity {
                #[doc(hidden)]
                pub mod in_kinds;
                #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::BodyId;
            }
            pub mod climb {
                #[doc(hidden)]
                pub mod in_kinds;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::BodyId;
            }
            pub mod floor {
                #[doc(hidden)]
                pub mod in_kinds;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::floor::in_kinds::Sensor;
                #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::BodyId;
            }
            #[doc(hidden)]
            pub mod in_kinds;
            pub mod motion;
            pub mod scale {
                #[doc(hidden)]
                pub mod in_kinds;
                #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
                #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
            }
            pub mod seat {
                #[doc(hidden)]
                pub mod in_kinds;
                #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
            }
            pub mod steady;
            pub mod translation {
                #[doc(hidden)]
                pub mod in_kinds;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::BodyId;
            }
            pub mod walk {
                pub mod flight {
                    #[doc(hidden)]
                    pub mod in_kinds;
                    #[allow(unused_imports)] pub(crate) use crate::world::gravity;
                    #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_kinds::Input;
                    #[allow(unused_imports)] pub(crate) use r_engine_solver::world::gravity::in_solver::Body;
                    #[allow(unused_imports)] pub(crate) use r_engine_solver::world::gravity::in_solver::Motion;
                    #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::BodyId;
                }
                #[doc(hidden)]
                pub mod in_kinds;
                pub mod mixed {
                    #[doc(hidden)]
                    pub mod in_kinds;
                    #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::walk::in_kinds::Reach;
                    #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::broad::in_solver::Bounds;
                }
                pub mod slice {
                    #[doc(hidden)]
                    pub mod in_kinds;
                    #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::BodyId;
                }
                #[doc(hidden)]
                pub mod tick;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::floor;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::motion;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::Bodies;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::BodyId;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::broad::in_solver::Bounds;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::collide::Pose;
            }
            #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
            #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::EnumItemId;
            #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
            #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        }
        #[doc(hidden)]
        pub mod in_kinds;
        pub use r_engine_solver::world::physics::in_solver;
        pub use r_engine_solver::world::physics::island;
        pub use r_engine_solver::world::physics::ldl;
        pub mod movers {
            pub mod activity {
                #[doc(hidden)]
                pub mod in_kinds;
                #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::BodyId;
            }
            pub mod alignment {
                #[doc(hidden)]
                pub mod in_kinds;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::movers::axes::Axes;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::rows::Row;
            }
            #[doc(hidden)]
            pub mod axes;
            #[doc(hidden)]
            pub mod in_kinds;
            #[doc(hidden)]
            pub mod properties;
            pub mod registry {
                #[doc(hidden)]
                pub mod in_kinds;
                #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
            }
            pub mod rocket {
                #[doc(hidden)]
                pub mod in_kinds;
            }
            pub mod startup {
                #[doc(hidden)]
                pub mod in_kinds;
            }
            pub mod velocity {
                #[doc(hidden)]
                pub mod in_kinds;
            }
        }
        pub use r_engine_solver::world::physics::parallel;
        pub use r_engine_solver::world::physics::rate;
        pub use r_engine_solver::world::physics::rows;
        pub mod skateboard {
            pub use r_engine_solver::world::physics::skateboard::*;
            #[doc(hidden)]
            pub mod in_kinds;
            pub use crate::world::physics::skateboard::in_kinds::Names;
            #[allow(unused_imports)] pub(crate) use crate::world::physics::skateboard::in_kinds::STEER_START;
        }
        pub mod sleep {
            #[doc(hidden)]
            pub mod in_kinds;
            #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::BodyId;
            pub use r_engine_solver::world::physics::sleep::in_solver;
        }
        pub use r_engine_solver::world::physics::solver;
        pub use r_engine_solver::world::physics::stiffness;
        pub mod summaries {
            #[doc(hidden)]
            pub mod in_kinds;
            #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        }
        #[allow(unused_imports)] pub(crate) use crate::world::query;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::in_solver::FlightShape;
    }
    pub mod query {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use crate::world::convex;
        #[allow(unused_imports)] pub(crate) use crate::world::query::in_kinds::Shape;
        #[allow(unused_imports)] pub(crate) use crate::world::query::in_kinds::ShapeNames;
        #[allow(unused_imports)] pub(crate) use glam::Affine3A;
        #[allow(unused_imports)] pub(crate) use glam::Vec3;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::EnumItemId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    }
    pub mod sound {
        #[doc(hidden)]
        pub mod in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    }
    pub mod terrain;
    pub mod wireframe;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
}
#[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::Options;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::default_repo;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::try_state_dir;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
