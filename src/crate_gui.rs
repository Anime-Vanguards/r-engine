//! The crate r-engine-gui, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_base::alloc;
pub mod animation {
    pub use r_engine_anim::animation::*;
}
pub mod boot_pack {
    pub use r_engine_kinds::boot_pack::*;
}
pub use r_engine_base::boundary;
pub mod census {
    pub use r_engine_engine::census::*;
}
pub use r_engine_base::client_profile;
pub use r_engine_base::content_id;
pub use r_engine_base::cost;
pub use r_engine_base::data;
pub mod derived {
    pub use r_engine_anim::derived::in_anim;
    pub use r_engine_anim::derived::in_anim::add_view;
    pub use r_engine_engine::derived::*;
    pub use r_engine_world::derived::in_world;
}
pub mod dom {
    pub use r_engine_engine::dom::*;
    pub use r_engine_world::dom::in_world;
}
pub mod editable {
    pub use r_engine_engine::editable::*;
}
pub use r_engine_base::env_track;
pub use r_engine_engine::emulator;
pub mod fetches {
    pub use r_engine_anim::fetches::*;
}
pub use r_engine_base::files;
pub mod gui;
pub use r_engine_anim::images;
pub use r_engine_anim::in_anim;
pub use r_engine_base::hostcall;
pub use r_engine_base::in_base;
pub use r_engine_engine::in_engine;
pub mod instance {
    pub use r_engine_engine::instance::*;
    #[doc(hidden)]
    pub mod in_gui;
    pub use crate::instance::in_gui::property_signal;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    #[allow(unused_imports)] pub(crate) use r_engine_base::signal::in_base::SignalId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
    pub use r_engine_sound::instance::in_sound;
    pub use r_engine_world::instance::in_world;
    pub use r_engine_world::instance::in_world::notify_changed;
    pub use r_engine_world::instance::in_world::raw_set;
}
pub mod launch {
    pub use r_engine_base::launch::in_base;
    pub use r_engine_project::launch::in_project;
}
pub mod loopback {
    pub mod bridge {
        pub use r_engine_engine::loopback::bridge::*;
    }
    pub mod copier {
        pub use r_engine_anim::loopback::copier::in_anim;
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
        pub use r_engine_sound::loopback::remotes::in_sound;
    }
    pub mod replicate {
        pub use r_engine_anim::loopback::replicate::in_anim;
        pub use r_engine_engine::loopback::replicate::in_engine;
        pub use r_engine_engine::loopback::replicate::streaming;
        pub use r_engine_kinds::loopback::replicate::in_kinds;
    }
    pub mod sendable {
        pub use r_engine_engine::loopback::sendable::in_engine;
        pub use r_engine_kinds::loopback::sendable::*;
    }
    pub mod thread {
        pub use r_engine_engine::loopback::thread::*;
    }
    pub mod wire {
        pub use r_engine_anim::loopback::wire::in_anim;
        pub use r_engine_kinds::loopback::wire::in_kinds;
    }
}
pub mod lua {
    pub use r_engine_engine::lua::*;
    pub mod actors {
        pub use r_engine_anim::lua::actors::in_anim;
        pub use r_engine_anim::lua::actors::in_anim::install;
        pub use r_engine_script::lua::actors::*;
    }
    pub mod arguments {
        pub use r_engine_anim::lua::arguments::in_anim;
        pub use r_engine_engine::lua::arguments::in_engine;
        pub use r_engine_engine::lua::arguments::in_engine::is_datatype;
        pub use r_engine_kinds::lua::arguments::in_kinds;
        pub use r_engine_luacore::lua::arguments::*;
        pub use r_engine_script::lua::arguments::in_script;
        pub use r_engine_script::lua::arguments::in_script::Signature;
        pub use r_engine_script::lua::arguments::in_script::signature;
    }
    pub mod bindable {
        pub use r_engine_anim::lua::bindable::*;
    }
    pub use r_engine_script::lua::builtins;
    pub mod cfunction {
        pub use r_engine_engine::lua::cfunction::in_engine;
        pub use r_engine_luacore::lua::cfunction::in_luacore;
    }
    pub mod convert {
        pub use r_engine_anim::lua::convert::in_anim;
        pub use r_engine_anim::lua::convert::in_anim::to_lua;
        pub use r_engine_engine::lua::convert::*;
    }
    pub mod curve_keys {
        pub use r_engine_anim::lua::curve_keys::in_anim;
        pub use r_engine_script::lua::curve_keys::in_script;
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
        pub use r_engine_anim::lua::instance::in_anim;
        pub use r_engine_luacore::lua::instance::in_luacore;
        pub use r_engine_sound::lua::instance::in_sound;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::lua::instance::in_sound::set_property;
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
        pub use r_engine_anim::lua::shared_table::in_anim;
        #[allow(unused_imports)] pub(crate) use r_engine_anim::lua::shared_table::in_anim::engine_work;
    }
    pub use r_engine_script::lua::sides;
    pub mod stand_ins {
        pub use r_engine_anim::lua::stand_ins::in_anim;
        pub use r_engine_anim::lua::stand_ins::in_anim::StandInInAnim;
        pub use r_engine_engine::lua::stand_ins::*;
        pub use r_engine_script::lua::stand_ins::in_script;
        pub use r_engine_script::lua::stand_ins::in_script::AT_ONCE;
        pub use r_engine_script::lua::stand_ins::in_script::SWITCHED_OFF;
        pub use r_engine_script::lua::stand_ins::in_script::StandInInScript;
    }
    pub mod stubs {
        pub use r_engine_kinds::lua::stubs::in_kinds;
        pub use r_engine_sound::lua::stubs::in_sound;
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
        pub use r_engine_anim::lua::vms::in_anim;
        pub use r_engine_anim::lua::vms::in_anim::received;
        pub use r_engine_script::lua::vms::*;
    }
}
pub mod luau_profile {
    pub use r_engine_base::luau_profile::*;
    pub use r_engine_engine::luau_profile::in_engine;
    pub use r_engine_engine::luau_profile::in_engine::ApiCall;
    pub use r_engine_engine::luau_profile::in_engine::engine_step;
    pub use r_engine_engine::luau_profile::in_engine::install;
    pub use r_engine_engine::luau_profile::in_engine::install_server;
    pub use r_engine_engine::luau_profile::in_engine::mark_frames;
    pub use r_engine_engine::luau_profile::in_engine::set_phase;
}
pub use r_engine_base::lune_json;
pub mod meshes {
    pub use r_engine_anim::meshes::*;
}
pub mod meshes_collision {
    pub use r_engine_anim::meshes_collision::in_anim;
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
pub use r_engine_base::microprofile;
pub mod mount {
    pub use r_engine_engine::mount::in_engine;
    pub use r_engine_project::mount::in_project;
}
pub mod output {
    pub use r_engine_base::output::*;
    pub use r_engine_engine::output::in_engine;
    pub use r_engine_engine::output::in_engine::Forward;
    pub use r_engine_engine::output::in_engine::Output;
}
pub mod path2d;
pub mod player_scripts {
    pub use r_engine_kinds::player_scripts::in_kinds;
}
pub use r_engine_base::profile;
pub mod profiler {
    pub use r_engine_engine::profiler::*;
    pub mod attribution {
        pub use r_engine_base::profiler::attribution::*;
        pub use r_engine_engine::profiler::attribution::in_engine;
    }
    pub mod memory {
        pub use r_engine_base::profiler::memory::*;
        pub use r_engine_engine::profiler::memory::in_engine;
        pub use r_engine_engine::profiler::memory::in_engine::resolver;
    }
    pub mod report {
        pub use r_engine_base::profiler::report::in_base;
        pub use r_engine_kinds::profiler::report::in_kinds;
    }
}
pub mod project {
    pub use r_engine_engine::project::in_engine;
    pub use r_engine_kinds::project::in_kinds;
    pub use r_engine_project::project::*;
    #[cfg(feature = "bundles")]
    pub mod model_assets {
        pub use r_engine_project::project::model_assets::*;
        pub mod conversion_digest {
            pub use r_engine_engine::project::model_assets::conversion_digest::*;
        }
        pub use r_engine_anim::project::model_assets::in_anim;
        pub use r_engine_anim::project::model_assets::in_anim::fetching_asset;
        pub use r_engine_anim::project::model_assets::in_anim::load_asset;
        pub use r_engine_engine::project::model_assets::in_engine;
        pub use r_engine_engine::project::model_assets::in_engine::BundleStore;
        pub use r_engine_engine::project::model_assets::in_engine::Decoding;
        pub use r_engine_engine::project::model_assets::in_engine::LoadedPlan;
        pub use r_engine_engine::project::model_assets::in_engine::LoadedPlans;
        pub use r_engine_engine::project::model_assets::in_engine::ModelAssets;
        pub use r_engine_engine::project::model_assets::in_engine::alias_source;
        pub use r_engine_engine::project::model_assets::in_engine::conversion_digest;
        pub use r_engine_engine::project::model_assets::in_engine::convert_file;
        pub use r_engine_engine::project::model_assets::in_engine::converted_key;
        pub use r_engine_engine::project::model_assets::in_engine::folder;
        pub use r_engine_engine::project::model_assets::in_engine::forget_stale_bundles;
        pub use r_engine_engine::project::model_assets::in_engine::keep;
        pub use r_engine_engine::project::model_assets::in_engine::keep_bundles;
        pub use r_engine_engine::project::model_assets::in_engine::keep_bundles_in;
        pub use r_engine_engine::project::model_assets::in_engine::kept_plan;
        pub use r_engine_engine::project::model_assets::in_engine::loaded_key;
        pub use r_engine_engine::project::model_assets::in_engine::loaded_plan;
        pub use r_engine_engine::project::model_assets::in_engine::place_all;
        pub use r_engine_engine::project::model_assets::in_engine::prepare_ahead;
        pub use r_engine_engine::project::model_assets::in_engine::read_plan;
        pub use r_engine_engine::project::model_assets::in_engine::remember;
        pub use r_engine_engine::project::model_assets::in_engine::share_aliases;
        pub use r_engine_engine::project::model_assets::in_engine::stop;
        pub use r_engine_engine::project::model_assets::in_engine::tags_for;
        pub use r_engine_engine::project::model_assets::in_engine::take_aliases;
        pub use r_engine_engine::project::model_assets::in_engine::warm;
    }
    pub mod plan {
        pub use r_engine_engine::project::plan::*;
        pub mod codec {
            pub use r_engine_engine::project::plan::codec::in_engine;
            pub use r_engine_project::project::plan::codec::*;
        }
    }
    pub use r_engine_engine::project::in_engine::ProjectState;
    pub use r_engine_engine::project::in_engine::SnapshotPlan;
    pub use r_engine_engine::project::in_engine::apply_studio_names;
    pub use r_engine_engine::project::in_engine::begin_root_listings;
    pub use r_engine_engine::project::in_engine::bundle_waits;
    pub use r_engine_engine::project::in_engine::convert_model;
    pub use r_engine_engine::project::in_engine::end_root_listings;
    pub use r_engine_engine::project::in_engine::find_child;
    pub use r_engine_engine::project::in_engine::find_module_by_path;
    pub use r_engine_engine::project::in_engine::instantiate_snapshot;
    pub use r_engine_engine::project::in_engine::load_model;
    pub use r_engine_engine::project::in_engine::load_snapshot;
    pub use r_engine_engine::project::in_engine::materialize;
    pub use r_engine_engine::project::in_engine::mount_children;
    pub use r_engine_engine::project::in_engine::mount_stand_in_packages;
    pub use r_engine_engine::project::in_engine::placeholder_used;
    pub use r_engine_engine::project::in_engine::rename;
    pub use r_engine_engine::project::in_engine::repo_path;
    pub use r_engine_engine::project::in_engine::resolve_rojo_refs;
    pub use r_engine_engine::project::in_engine::share_studio;
    pub use r_engine_engine::project::in_engine::snapshot_plan_path;
    pub use r_engine_engine::project::in_engine::snapshot_service;
    pub use r_engine_engine::project::in_engine::studio_share;
    pub use r_engine_engine::project::in_engine::take_studio;
    pub use r_engine_engine::project::in_engine::use_studio_hierarchy;
    pub use r_engine_engine::project::plan::LazyImport;
    pub use r_engine_engine::project::plan::ModelPlan;
    pub use r_engine_engine::project::plan::PlanProps;
    pub use r_engine_engine::project::plan::PlanPropsIter;
    pub use r_engine_engine::project::plan::before_method;
    pub use r_engine_engine::project::plan::convert_instances;
    pub use r_engine_engine::project::plan::find_unmade;
    pub use r_engine_engine::project::plan::materialize_lazy;
    pub use r_engine_engine::project::plan::materialize_lazy_subtree;
    pub use r_engine_engine::project::plan::materialize_region;
    pub use r_engine_kinds::project::in_kinds::SPARE_ROOT_LISTINGS;
}
pub mod record {
    pub mod encode {
        pub use r_engine_project::record::encode::in_project;
    }
    pub use r_engine_engine::record::in_engine;
    pub mod run {
        pub use r_engine_kinds::record::run::in_kinds;
    }
}
pub mod reflection {
    pub use r_engine_base::reflection::*;
    pub use r_engine_engine::reflection::in_engine;
}
pub use r_engine_project::rojo;
pub mod scheduler {
    pub use r_engine_anim::scheduler::in_anim;
    pub use r_engine_engine::scheduler::*;
    #[doc(hidden)]
    pub mod in_gui;
    #[allow(unused_imports)] pub(crate) use crate::profile;
    pub use crate::scheduler::in_gui::frame_idle;
    #[allow(unused_imports)] pub(crate) use crate::scheduler::in_gui::release_render_signals;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::scheduler::in_kinds::QueuedJob;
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
    pub mod clock {
        pub use r_engine_kinds::services::clock::in_kinds;
    }
    pub mod collections {
        pub use r_engine_engine::services::collections::in_engine;
        pub use r_engine_world::services::collections::in_world;
    }
    pub mod context_actions {
        pub use r_engine_anim::services::context_actions::in_anim;
        pub use r_engine_engine::services::context_actions::in_engine;
        pub use r_engine_kinds::services::context_actions::in_kinds;
    }
    pub mod core_settings {
        pub use r_engine_kinds::services::core_settings::in_kinds;
    }
    pub use r_engine_anim::services::in_anim;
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
        #[doc(hidden)]
        pub mod in_gui;
        #[allow(unused_imports)] pub(crate) use crate::services::players::in_gui::idle;
        pub use r_engine_kinds::services::players::in_kinds;
    }
    pub mod query {
        #[doc(hidden)]
        pub mod in_gui;
        #[allow(unused_imports)] pub(crate) use crate::services::query::in_gui::MAX_STEPS;
        pub use r_engine_kinds::services::query::in_kinds;
        pub use r_engine_world::services::query::in_world;
    }
    pub mod reflection_data {
        pub use r_engine_base::services::reflection_data::in_base;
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
        pub use r_engine_sound::services::tools::in_sound;
    }
    pub mod tween {
        pub use r_engine_anim::services::tween::in_anim;
        pub use r_engine_kinds::services::tween::in_kinds;
    }
    pub mod video_frame {
        pub use r_engine_kinds::services::video_frame::in_kinds;
    }
    #[allow(unused_imports)] pub(crate) use r_engine_anim::services::in_anim::method;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::Behaviors;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::GetterFn;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::MethodFn;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::find_service;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::getter;
}
pub mod signal {
    pub use r_engine_engine::signal::*;
}
pub use r_engine_base::sort;
pub use r_engine_base::sound_length;
pub mod sound_wave {
    pub use r_engine_base::sound_wave::*;
    pub use r_engine_engine::sound_wave::in_engine;
    pub use r_engine_engine::sound_wave::in_engine::WaveInEngine;
    pub use r_engine_engine::sound_wave::in_engine::mono;
}
pub mod styles;
pub use r_engine_base::testing;
pub mod text_measure {
    pub use r_engine_kinds::text_measure::*;
    pub mod cloud {
        pub use r_engine_kinds::text_measure::cloud::*;
        #[doc(hidden)]
        pub mod in_gui;
        pub use crate::text_measure::cloud::in_gui::family_faces;
        #[allow(unused_imports)] pub(crate) use crate::text_measure::cloud::in_gui::prepare;
        #[allow(unused_imports)] pub(crate) use crate::text_measure::cloud::in_gui::prepare_face;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::text_measure::WEIGHTS;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::text_measure::picked;
    }
    #[doc(hidden)]
    pub mod in_gui;
    #[doc(hidden)]
    pub mod rich;
    pub use crate::text_measure::in_gui::face;
    #[allow(unused_imports)] pub(crate) use crate::text_measure::in_gui::family_path;
    pub use crate::text_measure::in_gui::install;
    pub use crate::text_measure::in_gui::laid_out_loading;
    pub use crate::text_measure::in_gui::measure;
    pub use crate::text_measure::in_gui::prepare_cloud;
    pub use crate::text_measure::in_gui::prepare_cloud_numeric;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::gui::num::in_kinds::f32r;
}
pub use r_engine_base::timing;
pub mod trace {
    pub use r_engine_engine::trace::*;
}
pub use r_engine_base::value;
pub use r_engine_base::video_info;
pub use r_engine_base::vm_assert;
pub mod watchdog {
    pub use r_engine_base::watchdog::*;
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
        pub use r_engine_anim::world::camera::in_anim;
        pub use r_engine_world::world::camera::*;
    }
    pub mod camera_moves {
        pub use r_engine_anim::world::camera_moves::in_anim;
        pub use r_engine_world::world::camera_moves::*;
    }
    pub mod character_mood {
        pub use r_engine_engine::world::character_mood::in_engine;
        pub use r_engine_kinds::world::character_mood::in_kinds;
        pub use r_engine_world::world::character_mood::in_world;
    }
    pub mod character_sounds {
        pub use r_engine_sound::world::character_sounds::*;
    }
    pub mod convex {
        pub use r_engine_kinds::world::convex::in_kinds;
        pub use r_engine_kinds::world::convex::in_kinds::sweep_sphere_triangle;
        pub use r_engine_solver::world::convex::*;
    }
    pub mod csg {
        pub use r_engine_anim::world::csg::in_anim;
        pub use r_engine_sound::world::csg::*;
    }
    pub mod default_listener {
        pub use r_engine_kinds::world::default_listener::in_kinds;
        pub use r_engine_world::world::default_listener::in_world;
    }
    pub mod gravity {
        pub use r_engine_anim::world::gravity::in_anim;
        pub use r_engine_engine::world::gravity::in_engine;
        pub use r_engine_kinds::world::gravity::compound;
        pub use r_engine_kinds::world::gravity::in_kinds;
        pub use r_engine_physics::world::gravity::in_physics;
        pub use r_engine_solver::world::gravity::in_solver;
        pub use r_engine_world::world::gravity::in_world;
    }
    pub mod humanoid {
        pub use r_engine_engine::world::humanoid::in_engine;
        pub use r_engine_kinds::world::humanoid::in_kinds;
    }
    pub use r_engine_anim::world::in_anim;
    pub use r_engine_sound::world::in_sound;
    pub mod interact {
        pub use r_engine_sound::world::interact::*;
    }
    pub mod joints {
        pub use r_engine_physics::world::joints::*;
        pub use r_engine_world::world::joints::in_world;
        pub mod listed {
            pub use r_engine_engine::world::joints::listed::*;
            pub use r_engine_physics::world::joints::listed::in_physics;
        }
        pub use r_engine_world::world::joints::in_world::install;
        pub use r_engine_world::world::joints::in_world::move_alone;
        pub use r_engine_world::world::joints::in_world::property_changed;
        pub use r_engine_world::world::joints::in_world::reparented;
    }
    pub mod mouse {
        pub use r_engine_anim::world::mouse::in_anim;
        pub use r_engine_anim::world::mouse::in_anim::install;
        pub use r_engine_world::world::mouse::*;
    }
    pub mod navigation {
        pub use r_engine_sound::world::navigation::*;
    }
    pub mod ownership {
        pub use r_engine_engine::world::ownership::in_engine;
        pub use r_engine_kinds::world::ownership::in_kinds;
    }
    pub mod part_sensor {
        pub use r_engine_anim::world::part_sensor::in_anim;
        pub use r_engine_world::world::part_sensor::*;
    }
    pub mod parts {
        pub use r_engine_anim::world::parts::in_anim;
        pub use r_engine_world::world::parts::*;
    }
    pub mod physics {
        pub use r_engine_engine::world::physics::*;
        pub mod body {
            pub use r_engine_engine::world::physics::body::in_engine;
            pub use r_engine_engine::world::physics::body::in_engine::BodiesInEngine;
            pub use r_engine_engine::world::physics::body::in_engine::MeshFloorInEngine;
            pub use r_engine_solver::world::physics::body::*;
        }
        pub mod constraints {
            pub use r_engine_anim::world::physics::constraints::*;
            pub mod animation {
                pub use r_engine_engine::world::physics::constraints::animation::*;
            }
            pub mod articulated {
                pub use r_engine_engine::world::physics::constraints::articulated::*;
                pub use r_engine_world::world::physics::constraints::articulated::in_world;
            }
            pub mod cylindrical {
                pub use r_engine_engine::world::physics::constraints::cylindrical::*;
            }
            pub mod distance {
                pub use r_engine_engine::world::physics::constraints::distance::*;
                pub use r_engine_world::world::physics::constraints::distance::in_world;
            }
            pub mod drive {
                pub use r_engine_engine::world::physics::constraints::drive::*;
            }
            pub mod geometry {
                pub use r_engine_engine::world::physics::constraints::geometry::*;
            }
            pub mod inputs {
                pub use r_engine_engine::world::physics::constraints::inputs::*;
            }
            pub mod torsion {
                pub use r_engine_engine::world::physics::constraints::torsion::*;
            }
        }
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
    pub use r_engine_sound::world::region;
    pub mod sound {
        pub use r_engine_anim::world::sound::in_anim;
        pub use r_engine_anim::world::sound::in_anim::play;
        pub use r_engine_anim::world::sound::in_anim::resume;
        pub use r_engine_sound::world::sound::*;
    }
    pub mod terrain {
        pub use r_engine_anim::world::terrain::in_anim;
        pub use r_engine_anim::world::terrain::in_anim::install;
        pub use r_engine_kinds::world::terrain::*;
        pub use r_engine_physics::world::terrain::in_physics;
        pub use r_engine_physics::world::terrain::in_physics::MATERIALS;
        pub use r_engine_sound::world::terrain::in_sound;
        pub use r_engine_sound::world::terrain::in_sound::GRASS;
        pub use r_engine_sound::world::terrain::in_sound::MOST_READ;
        pub use r_engine_sound::world::terrain::in_sound::VoxelsInSound;
        pub use r_engine_sound::world::terrain::in_sound::channel_occupancy;
        pub use r_engine_sound::world::terrain::in_sound::channel_steps;
        pub use r_engine_sound::world::terrain::in_sound::checked_region;
        pub use r_engine_sound::world::terrain::in_sound::crater;
        pub use r_engine_sound::world::terrain::in_sound::fill_guard;
        pub use r_engine_sound::world::terrain::in_sound::version;
        pub use r_engine_sound::world::terrain::in_sound::voxels_on;
        pub use r_engine_sound::world::terrain::in_sound::written_steps;
    }
    pub mod terrain_cells {
        pub use r_engine_anim::world::terrain_cells::in_anim;
        pub use r_engine_anim::world::terrain_cells::in_anim::install;
        pub use r_engine_world::world::terrain_cells::*;
    }
    pub mod terrain_colors {
        pub use r_engine_anim::world::terrain_colors::in_anim;
        pub use r_engine_anim::world::terrain_colors::in_anim::install;
        pub use r_engine_world::world::terrain_colors::*;
    }
    pub mod terrain_saved {
        pub use r_engine_sound::world::terrain_saved::in_sound;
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
}
#[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::Extension;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::Watch;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::state_dir;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Hooks;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
