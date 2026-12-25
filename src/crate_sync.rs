//! The crate r-engine-sync, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_base::alloc;
pub mod animation {
    pub use r_engine_anim::animation::*;
    pub mod curves {
        pub use r_engine_anim::animation::curves::*;
        pub use r_engine_services::animation::curves::in_services;
        pub use r_engine_services::animation::curves::in_services::install;
    }
    pub use r_engine_services::animation::in_services;
    pub mod members {
        pub use r_engine_anim::animation::members::*;
        pub use r_engine_services::animation::members::in_services;
    }
    pub mod source {
        pub use r_engine_anim::animation::source::*;
        pub use r_engine_services::animation::source::in_services;
        pub use r_engine_services::animation::source::in_services::animation_clip;
        pub use r_engine_services::animation::source::in_services::sequence;
    }
    pub use r_engine_services::animation::in_services::arrivals;
    pub use r_engine_services::animation::in_services::install;
    #[allow(unused_imports)] pub(crate) use r_engine_services::animation::in_services::receive;
    pub use r_engine_services::animation::in_services::step;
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
    pub use r_engine_lualib::derived::in_lualib;
    pub use r_engine_lualib::derived::in_lualib::install;
    pub use r_engine_world::derived::in_world;
}
pub mod dom {
    pub use r_engine_engine::dom::*;
    pub use r_engine_world::dom::in_world;
}
pub mod editable {
    pub use r_engine_engine::editable::*;
}
pub mod emulator {
    pub use r_engine_engine::emulator::*;
    pub use r_engine_motion::emulator::in_motion;
    pub use r_engine_services::emulator::in_services;
    #[doc(hidden)]
    pub mod in_sync;
    pub use crate::emulator::in_sync::EmulatorInSync;
    #[allow(unused_imports)] pub(crate) use crate::scheduler;
    pub use r_engine_motion::emulator::in_motion::EmulatorInMotion;
    pub use r_engine_services::emulator::in_services::EmulatorInServices;
}
pub use r_engine_base::env_track;
pub mod fetches {
    pub use r_engine_anim::fetches::*;
    pub use r_engine_services::fetches::in_services;
    pub use r_engine_services::fetches::in_services::give;
    pub use r_engine_services::fetches::in_services::take;
}
pub use r_engine_base::files;
pub mod gui {
    pub use r_engine_gui::gui::*;
    pub use r_engine_services::gui::in_services;
    pub mod layout {
        pub use r_engine_engine::gui::layout::*;
        pub use r_engine_gui::gui::layout::in_gui;
        pub mod install {
            pub use r_engine_gui::gui::layout::install::*;
            pub use r_engine_services::gui::layout::install::in_services;
            pub use r_engine_services::gui::layout::install::in_services::install;
            pub use r_engine_services::gui::layout::install::in_services::install_server;
        }
        pub mod pages {
            pub use r_engine_gui::gui::layout::pages::*;
            pub use r_engine_services::gui::layout::pages::in_services;
        }
        pub mod pass {
            pub use r_engine_gui::gui::layout::pass::*;
        }
        pub mod record {
            pub use r_engine_gui::gui::layout::record::in_gui;
            pub use r_engine_gui::gui::layout::record::in_gui::absolute_position;
            pub use r_engine_gui::gui::layout::record::in_gui::compose;
            pub use r_engine_gui::gui::layout::record::in_gui::rotation_about;
            pub use r_engine_kinds::gui::layout::record::*;
        }
        pub use r_engine_gui::gui::layout::in_gui::profile_time;
        pub use r_engine_gui::gui::layout::install::displayed_roots;
        pub use r_engine_gui::gui::layout::install::ensure;
        pub use r_engine_gui::gui::layout::install::ensure_uncharged;
        pub use r_engine_gui::gui::layout::install::ensure_with_state;
        pub use r_engine_gui::gui::layout::install::invalidate;
        pub use r_engine_gui::gui::layout::install::mark_changed;
        pub use r_engine_gui::gui::layout::install::page_layout;
        pub use r_engine_gui::gui::layout::install::pages;
        pub use r_engine_gui::gui::layout::install::resize_screen;
        pub use r_engine_gui::gui::layout::install::set_focused_box;
        pub use r_engine_gui::gui::layout::install::start;
        pub use r_engine_gui::gui::layout::install::stats_snapshot;
        pub use r_engine_gui::gui::layout::install::topbar_moved;
        pub use r_engine_gui::gui::layout::install::turn_page;
        pub use r_engine_gui::gui::layout::install::turn_page_by;
        pub use r_engine_gui::gui::layout::install::update_all;
        pub use r_engine_gui::gui::layout::record::in_gui::absolute_position;
        pub use r_engine_services::gui::layout::install::in_services::install;
        pub use r_engine_services::gui::layout::install::in_services::install_server;
    }
    pub mod styled {
        pub use r_engine_engine::gui::styled::*;
        pub use r_engine_gui::gui::styled::in_gui;
        pub use r_engine_gui::gui::styled::in_gui::PartRef;
        pub use r_engine_gui::gui::styled::in_gui::part_get;
        pub use r_engine_gui::gui::styled::in_gui::seen_ref_get;
    }
    pub mod text {
        pub use r_engine_engine::gui::text::in_engine;
        pub use r_engine_engine::gui::text::in_engine::StudioText;
        pub use r_engine_engine::gui::text::in_engine::TextLayouter;
        pub use r_engine_kinds::gui::text::*;
    }
    pub use r_engine_services::gui::in_services::install;
}
pub use r_engine_anim::images;
pub use r_engine_anim::in_anim;
pub use r_engine_base::hostcall;
pub use r_engine_base::in_base;
pub use r_engine_engine::in_engine;
pub mod instance {
    pub use r_engine_engine::instance::*;
    pub use r_engine_gui::instance::in_gui;
    pub use r_engine_gui::instance::in_gui::property_signal;
    pub use r_engine_services::instance::in_services;
    pub use r_engine_services::instance::in_services::add_tag;
    pub use r_engine_services::instance::in_services::begin_destroy;
    pub use r_engine_services::instance::in_services::finish_destroy;
    pub use r_engine_services::instance::in_services::new_instance;
    pub use r_engine_services::instance::in_services::remove_tag;
    pub use r_engine_services::instance::in_services::set_attribute;
    pub use r_engine_services::instance::in_services::set_parent;
    #[allow(unused_imports)] pub(crate) use r_engine_services::instance::in_services::set_parent_unlocked;
    pub use r_engine_sound::instance::in_sound;
    pub use r_engine_world::instance::in_world;
    pub use r_engine_world::instance::in_world::notify_changed;
    pub use r_engine_world::instance::in_world::raw_set;
}
pub mod launch {
    pub use r_engine_motion::launch::*;
}
pub mod loopback;
pub mod lua {
    pub use r_engine_engine::lua::*;
    pub mod actors {
        pub use r_engine_anim::lua::actors::in_anim;
        pub use r_engine_anim::lua::actors::in_anim::install;
        pub use r_engine_script::lua::actors::*;
        pub use r_engine_services::lua::actors::in_services;
        pub use r_engine_services::lua::actors::in_services::parallel_point;
    }
    pub mod arguments {
        pub use r_engine_anim::lua::arguments::in_anim;
        pub use r_engine_engine::lua::arguments::in_engine;
        pub use r_engine_engine::lua::arguments::in_engine::is_datatype;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::arguments::in_engine::object_cast;
        pub use r_engine_kinds::lua::arguments::in_kinds;
        pub use r_engine_luacore::lua::arguments::*;
        pub use r_engine_script::lua::arguments::in_script;
        pub use r_engine_script::lua::arguments::in_script::Signature;
        pub use r_engine_script::lua::arguments::in_script::signature;
    }
    pub mod bindable {
        pub use r_engine_anim::lua::bindable::*;
        pub use r_engine_services::lua::bindable::in_services;
    }
    pub mod builtins {
        pub use r_engine_script::lua::builtins::*;
        pub use r_engine_services::lua::builtins::in_services;
        pub use r_engine_services::lua::builtins::in_services::coroutine_function;
        pub use r_engine_services::lua::builtins::in_services::output_function;
    }
    pub mod cfunction {
        pub use r_engine_services::lua::cfunction::*;
    }
    pub mod convert {
        pub use r_engine_anim::lua::convert::in_anim;
        pub use r_engine_anim::lua::convert::in_anim::to_lua;
        pub use r_engine_engine::lua::convert::*;
    }
    pub mod curve_keys {
        pub use r_engine_services::lua::curve_keys::*;
    }
    pub mod float_mode {
        pub use r_engine_script::lua::float_mode::*;
    }
    pub mod globals {
        pub use r_engine_lualib::lua::globals::*;
        pub use r_engine_motion::lua::globals::in_motion;
        #[doc(hidden)]
        pub mod in_sync;
        pub use crate::lua::globals::in_sync::CallInSync;
        #[allow(unused_imports)] pub(crate) use crate::scheduler;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        pub use r_engine_motion::lua::globals::in_motion::start;
    }
    pub use r_engine_services::lua::in_services;
    pub mod instance {
        pub use r_engine_lualib::lua::instance::*;
        pub use r_engine_motion::lua::instance::in_motion;
        pub mod write_flags {
            pub use r_engine_lualib::lua::instance::write_flags::in_lualib;
            pub use r_engine_lualib::lua::instance::write_flags::in_lualib::PRE_STORE;
            pub use r_engine_services::lua::instance::write_flags::*;
        }
        pub use r_engine_motion::lua::instance::in_motion::assign;
        pub use r_engine_motion::lua::instance::in_motion::register;
        pub use r_engine_motion::lua::instance::in_motion::script_set_property;
        pub use r_engine_motion::lua::instance::in_motion::script_set_property_planned;
    }
    pub use r_engine_script::lua::leaks;
    pub use r_engine_script::lua::light_keys;
    pub mod listed_members {
        pub use r_engine_services::lua::listed_members::*;
    }
    pub mod loading {
        pub use r_engine_script::lua::loading::*;
        pub use r_engine_services::lua::loading::in_services;
        pub use r_engine_services::lua::loading::in_services::loadmodule;
    }
    pub mod modules {
        pub use r_engine_script::lua::modules::*;
        pub mod aliases {
            pub use r_engine_script::lua::modules::aliases::*;
            pub use r_engine_services::lua::modules::aliases::in_services;
        }
        pub use r_engine_services::lua::modules::in_services;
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
        pub use r_engine_services::lua::modules::in_services::compile_for_loadmodule;
        pub use r_engine_services::lua::modules::in_services::compile_in;
        pub use r_engine_services::lua::modules::in_services::compile_named;
        pub use r_engine_services::lua::modules::in_services::environment;
        pub use r_engine_services::lua::modules::in_services::environment_in;
        pub use r_engine_services::lua::modules::in_services::environment_with;
        pub use r_engine_services::lua::modules::in_services::require_begin;
    }
    pub use r_engine_script::lua::normalize;
    pub mod raw {
        pub use r_engine_engine::lua::raw::*;
        pub use r_engine_lualib::lua::raw::in_lualib;
        pub use r_engine_motion::lua::raw::in_motion;
        pub use r_engine_motion::lua::raw::in_motion::install;
        pub use r_engine_motion::lua::raw::in_motion::set_metatable;
        pub use r_engine_services::lua::raw::in_services;
        pub use r_engine_services::lua::raw::in_services::instance_new_function;
        pub use r_engine_services::lua::raw::in_services::remember_index_function;
        pub use r_engine_services::lua::raw::in_services::set_table_namecall;
    }
    pub mod refs {
        pub use r_engine_engine::lua::refs::in_engine;
        pub use r_engine_engine::lua::refs::in_engine::admit;
        pub use r_engine_engine::lua::refs::in_engine::at_capacity;
        pub use r_engine_luacore::lua::refs::*;
    }
    pub mod secret {
        pub use r_engine_script::lua::secret::*;
        pub use r_engine_services::lua::secret::in_services;
        pub use r_engine_services::lua::secret::in_services::register;
    }
    pub mod shared_table {
        pub use r_engine_lualib::lua::shared_table::*;
    }
    pub use r_engine_script::lua::sides;
    pub mod stand_ins {
        pub use r_engine_anim::lua::stand_ins::in_anim;
        pub use r_engine_anim::lua::stand_ins::in_anim::StandInInAnim;
        #[allow(unused_imports)] pub(crate) use r_engine_anim::lua::stand_ins::in_anim::answer;
        pub use r_engine_engine::lua::stand_ins::*;
        pub use r_engine_script::lua::stand_ins::in_script;
        pub use r_engine_script::lua::stand_ins::in_script::AT_ONCE;
        pub use r_engine_script::lua::stand_ins::in_script::SWITCHED_OFF;
        pub use r_engine_script::lua::stand_ins::in_script::StandInInScript;
    }
    pub mod stubs {
        pub use r_engine_motion::lua::stubs::*;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::lua::stubs::in_sound::STUBS;
    }
    pub use r_engine_script::lua::thread_safety;
    pub mod types {
        pub use r_engine_motion::lua::types::in_motion;
        pub use r_engine_motion::lua::types::in_motion::register;
        pub use r_engine_script::lua::types::*;
        pub use r_engine_services::lua::types::in_services;
    }
    pub mod users {
        pub use r_engine_script::lua::users::*;
        pub use r_engine_services::lua::users::in_services;
        pub use r_engine_services::lua::users::in_services::register;
    }
    pub use r_engine_script::lua::vector_methods;
    pub mod vms {
        pub use r_engine_anim::lua::vms::in_anim;
        pub use r_engine_script::lua::vms::*;
        pub use r_engine_services::lua::vms::in_services;
        pub use r_engine_services::lua::vms::in_services::studio_globals;
    }
    pub use r_engine_motion::lua::globals::in_motion::start;
    pub use r_engine_services::lua::cfunction::over_rust as named;
    pub use r_engine_services::lua::in_services::library_function;
    pub use r_engine_services::lua::in_services::wrapped;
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
    pub use r_engine_motion::mount::*;
}
pub mod output {
    pub use r_engine_base::output::*;
    pub use r_engine_engine::output::in_engine;
    pub use r_engine_engine::output::in_engine::Output;
}
pub mod path2d {
    pub use r_engine_gui::path2d::*;
}
pub mod player_scripts {
    pub use r_engine_services::player_scripts::*;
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
    pub use r_engine_services::project::in_services;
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
        pub use r_engine_services::project::model_assets::in_services;
        pub use r_engine_services::project::model_assets::in_services::before_child;
        pub use r_engine_services::project::model_assets::in_services::before_leaving;
        pub use r_engine_services::project::model_assets::in_services::before_parent;
        pub use r_engine_services::project::model_assets::in_services::import_tagged;
        pub use r_engine_services::project::model_assets::in_services::materialize;
        pub use r_engine_services::project::model_assets::in_services::mount;
        pub use r_engine_services::project::model_assets::in_services::requested;
        pub use r_engine_services::project::model_assets::in_services::reveal;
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
    pub use r_engine_services::project::in_services::Prescan;
    #[allow(unused_imports)] pub(crate) use r_engine_services::project::in_services::give_migrated_lighting;
    pub use r_engine_services::project::in_services::materialize_deep;
    pub use r_engine_services::project::in_services::mount_at;
    pub use r_engine_services::project::in_services::mount_at_with_node;
    pub use r_engine_services::project::in_services::mount_layout_root;
    pub use r_engine_services::project::in_services::mount_place_content;
    pub use r_engine_services::project::in_services::mount_subtree;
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
    pub use r_engine_gui::scheduler::in_gui;
    pub use r_engine_physics::scheduler::in_physics;
    pub use r_engine_script::scheduler::in_script;
    pub use r_engine_services::scheduler::in_services;
    #[doc(hidden)]
    pub mod in_sync;
    #[allow(unused_imports)] pub(crate) use crate::profile;
    pub use crate::scheduler::in_sync::run_until;
    pub use crate::scheduler::in_sync::step;
    pub use crate::scheduler::in_sync::step_display;
    pub use crate::scheduler::in_sync::step_display_duration;
    pub use crate::scheduler::in_sync::step_one;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::BeatClock;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    pub use r_engine_gui::scheduler::in_gui::frame_idle;
    pub use r_engine_script::scheduler::in_script::use_recorded_clock;
    pub use r_engine_services::scheduler::in_services::deliver_log;
    pub use r_engine_services::scheduler::in_services::flush_deferred;
    pub use r_engine_services::scheduler::in_services::flush_deferred_once;
    #[allow(unused_imports)] pub(crate) use r_engine_services::scheduler::in_services::heartbeat_handlers;
    #[allow(unused_imports)] pub(crate) use r_engine_services::scheduler::in_services::render;
    #[allow(unused_imports)] pub(crate) use r_engine_services::scheduler::in_services::run_hooks;
    #[allow(unused_imports)] pub(crate) use r_engine_services::scheduler::in_services::run_timers;
    pub use r_engine_services::scheduler::in_services::skip_idle;
}
pub mod scripts {
    pub use r_engine_engine::scripts::*;
    pub use r_engine_services::scripts::in_services;
    pub use r_engine_services::scripts::in_services::run_start;
    pub use r_engine_services::scripts::in_services::start_now;
}
pub mod services {
    pub use r_engine_services::services::*;
    pub mod audio {
        pub use r_engine_guiserv::services::audio::*;
    }
    pub mod context_actions {
        pub use r_engine_guiserv::services::context_actions::*;
    }
    pub use r_engine_guiserv::services::in_guiserv;
    pub use r_engine_guiserv::services::input_actions;
    pub use r_engine_motion::services::in_motion;
    pub mod localization {
        pub use r_engine_guiserv::services::localization::*;
    }
    pub mod physics {
        pub use r_engine_guiserv::services::physics::*;
    }
    pub mod players {
        pub use r_engine_lualib::services::players::in_lualib;
        pub use r_engine_motion::services::players::in_motion;
        pub use r_engine_services::services::players::*;
        #[doc(hidden)]
        pub mod in_sync;
        #[allow(unused_imports)] pub(crate) use crate::services::players::in_sync::network_step;
        #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::Muted;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::services::players::in_engine::in_players;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::players::in_kinds::Kick;
        pub use r_engine_lualib::services::players::in_lualib::join;
    }
    pub use r_engine_guiserv::services::text_focus;
    pub mod tools {
        pub use r_engine_guiserv::services::tools::in_guiserv;
        #[allow(unused_imports)] pub(crate) use r_engine_guiserv::services::tools::in_guiserv::client_joined;
        #[allow(unused_imports)] pub(crate) use r_engine_guiserv::services::tools::in_guiserv::from_client;
        #[allow(unused_imports)] pub(crate) use r_engine_guiserv::services::tools::in_guiserv::received;
        #[allow(unused_imports)] pub(crate) use r_engine_guiserv::services::tools::in_guiserv::set_loopback_client;
        pub use r_engine_services::services::tools::*;
    }
    pub mod tween {
        pub use r_engine_guiserv::services::tween::*;
        pub use r_engine_motion::services::tween::in_motion;
        pub use r_engine_motion::services::tween::in_motion::install;
    }
    pub use r_engine_guiserv::services::in_guiserv::install_gui_behaviors;
    pub use r_engine_motion::services::in_motion::install;
}
pub mod signal {
    pub use r_engine_engine::signal::*;
}
pub mod sort {
    pub use r_engine_base::sort::*;
    #[allow(unused_imports)] pub(crate) use r_engine_base::sort::order::by_key;
}
pub use r_engine_base::sound_length;
pub mod sound_wave {
    pub use r_engine_base::sound_wave::*;
    pub use r_engine_engine::sound_wave::in_engine;
    pub use r_engine_engine::sound_wave::in_engine::WaveInEngine;
    pub use r_engine_engine::sound_wave::in_engine::mono;
}
pub mod styles {
    pub use r_engine_gui::styles::*;
    pub use r_engine_services::styles::in_services;
    pub mod lists {
        pub use r_engine_gui::styles::lists::*;
        pub use r_engine_services::styles::lists::in_services;
    }
    pub mod query {
        pub use r_engine_engine::styles::query::*;
        pub use r_engine_gui::styles::query::in_gui;
    }
    pub mod transition {
        pub use r_engine_engine::styles::transition::*;
        pub use r_engine_gui::styles::transition::in_gui;
    }
}
pub use r_engine_base::testing;
pub mod text_measure {
    pub use r_engine_kinds::text_measure::*;
    pub mod cloud {
        pub use r_engine_gui::text_measure::cloud::in_gui;
        pub use r_engine_gui::text_measure::cloud::in_gui::family_faces;
        pub use r_engine_kinds::text_measure::cloud::*;
    }
    pub use r_engine_gui::text_measure::in_gui;
    pub use r_engine_gui::text_measure::in_gui::face;
    pub use r_engine_gui::text_measure::in_gui::install;
    pub use r_engine_gui::text_measure::in_gui::laid_out_loading;
    pub use r_engine_gui::text_measure::in_gui::measure;
    pub use r_engine_gui::text_measure::in_gui::prepare_cloud;
    pub use r_engine_gui::text_measure::in_gui::prepare_cloud_numeric;
    pub use r_engine_gui::text_measure::rich;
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
        pub use r_engine_services::world::camera::in_services;
        pub use r_engine_services::world::camera::in_services::install;
        pub use r_engine_world::world::camera::*;
    }
    pub mod camera_moves {
        pub use r_engine_anim::world::camera_moves::in_anim;
        pub use r_engine_world::world::camera_moves::*;
    }
    pub mod character_mood {
        pub use r_engine_services::world::character_mood::*;
    }
    pub mod character_sounds {
        pub use r_engine_services::world::character_sounds::in_services;
        #[allow(unused_imports)] pub(crate) use r_engine_services::world::character_sounds::in_services::network_step;
        pub use r_engine_sound::world::character_sounds::*;
    }
    pub mod convex {
        pub use r_engine_kinds::world::convex::in_kinds;
        pub use r_engine_kinds::world::convex::in_kinds::sweep_sphere_triangle;
    }
    pub mod csg {
        pub use r_engine_anim::world::csg::in_anim;
        pub use r_engine_sound::world::csg::*;
    }
    pub mod default_listener {
        pub use r_engine_services::world::default_listener::*;
    }
    pub mod gravity {
        pub use r_engine_motion::world::gravity::*;
    }
    pub mod humanoid {
        pub use r_engine_motion::world::humanoid::*;
    }
    pub use r_engine_anim::world::in_anim;
    pub use r_engine_motion::world::in_motion;
    pub mod interact {
        pub use r_engine_services::world::interact::in_services;
        pub use r_engine_services::world::interact::in_services::key;
        pub use r_engine_sound::world::interact::*;
    }
    pub mod joints {
        pub use r_engine_physics::world::joints::*;
        pub use r_engine_services::world::joints::in_services;
        pub use r_engine_world::world::joints::in_world;
        pub mod listed {
            pub use r_engine_engine::world::joints::listed::*;
            pub use r_engine_physics::world::joints::listed::in_physics;
        }
        pub mod unread {
            #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::unread::in_engine::Loose;
            pub use r_engine_physics::world::joints::unread::*;
        }
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::grid_root;
        pub use r_engine_services::world::joints::in_services::join_to_outsiders;
        pub use r_engine_services::world::joints::in_services::make_joints;
        pub use r_engine_services::world::joints::in_services::make_model_joints;
        pub use r_engine_services::world::joints::in_services::unjoin_from_outsiders;
        pub use r_engine_world::world::joints::in_world::install;
        pub use r_engine_world::world::joints::in_world::move_alone;
        pub use r_engine_world::world::joints::in_world::property_changed;
        pub use r_engine_world::world::joints::in_world::reparented;
    }
    pub mod model_bounds {
        pub use r_engine_services::world::model_bounds::in_services;
        pub use r_engine_world::world::model_bounds::*;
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
        pub use r_engine_motion::world::ownership::*;
    }
    pub mod part_sensor {
        pub use r_engine_anim::world::part_sensor::in_anim;
        pub use r_engine_world::world::part_sensor::*;
    }
    pub mod parts {
        pub use r_engine_anim::world::parts::in_anim;
        pub use r_engine_motion::world::parts::in_motion;
        pub use r_engine_motion::world::parts::in_motion::install;
        pub use r_engine_services::world::parts::in_services;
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
            pub use r_engine_engine::world::physics::constraints::animation;
            pub mod articulated {
                pub use r_engine_engine::world::physics::constraints::articulated::*;
                pub use r_engine_world::world::physics::constraints::articulated::in_world;
            }
            pub use r_engine_engine::world::physics::constraints::cylindrical;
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
            pub use r_engine_motion::world::physics::controllers::*;
        }
        pub mod endpoint {
            pub use r_engine_engine::world::physics::endpoint::in_engine;
            pub use r_engine_solver::world::physics::endpoint::*;
        }
        pub mod events {
            pub use r_engine_motion::world::physics::events::*;
        }
        pub mod fallen {
            pub use r_engine_engine::world::physics::fallen::*;
            pub use r_engine_motion::world::physics::fallen::in_motion;
            pub use r_engine_motion::world::physics::fallen::in_motion::below_height;
        }
        pub mod humanoid {
            pub use r_engine_motion::world::physics::humanoid::*;
            pub mod activity {
                pub use r_engine_engine::world::physics::humanoid::activity::*;
            }
            pub mod climb {
                pub use r_engine_services::world::physics::humanoid::climb::*;
            }
            pub mod floor {
                pub use r_engine_services::world::physics::humanoid::floor::*;
            }
            pub mod motion {
                pub use r_engine_kinds::world::physics::humanoid::motion::*;
                pub use r_engine_motion::world::physics::humanoid::motion::in_motion;
                pub use r_engine_motion::world::physics::humanoid::motion::in_motion::AIR_ACCELERATION;
                pub use r_engine_motion::world::physics::humanoid::motion::in_motion::clearance;
                pub use r_engine_motion::world::physics::humanoid::motion::in_motion::drive_speed;
                pub use r_engine_motion::world::physics::humanoid::motion::in_motion::launch_falls_short;
                pub use r_engine_motion::world::physics::humanoid::motion::in_motion::launch_speed;
                pub use r_engine_motion::world::physics::humanoid::motion::in_motion::pushed_change;
                pub use r_engine_motion::world::physics::humanoid::motion::in_motion::touchdown_speed;
                pub use r_engine_motion::world::physics::humanoid::motion::in_motion::walk_velocity;
                pub use r_engine_services::world::physics::humanoid::motion::in_services;
            }
            pub mod steady {
                pub use r_engine_kinds::world::physics::humanoid::steady::*;
                pub use r_engine_motion::world::physics::humanoid::steady::in_motion;
                pub use r_engine_services::world::physics::humanoid::steady::in_services;
            }
            pub mod translation {
                pub use r_engine_engine::world::physics::humanoid::translation::*;
                pub use r_engine_motion::world::physics::humanoid::translation::in_motion;
                pub use r_engine_services::world::physics::humanoid::translation::in_services;
                pub use r_engine_services::world::physics::humanoid::translation::in_services::GroupsInServices;
            }
        }
        pub use r_engine_motion::world::physics::in_motion;
        pub use r_engine_physics::world::physics::in_physics;
        pub use r_engine_services::world::physics::in_services;
        pub mod movers {
            pub use r_engine_engine::world::physics::movers::*;
            pub mod axes {
                pub use r_engine_engine::world::physics::movers::axes::in_engine;
                pub use r_engine_kinds::world::physics::movers::axes::*;
            }
            pub use r_engine_motion::world::physics::movers::in_motion;
            pub mod properties {
                pub use r_engine_engine::world::physics::movers::properties::in_engine;
                pub use r_engine_kinds::world::physics::movers::properties::*;
            }
            pub mod registry {
                pub use r_engine_engine::world::physics::movers::registry::*;
                pub use r_engine_motion::world::physics::movers::registry::in_motion;
            }
        }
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
            pub use r_engine_motion::world::physics::summaries::*;
        }
        pub mod terrain {
            pub use r_engine_engine::world::physics::terrain::*;
            pub use r_engine_motion::world::physics::terrain::in_motion;
            pub use r_engine_motion::world::physics::terrain::in_motion::GRASS;
            pub use r_engine_motion::world::physics::terrain::in_motion::GroundInMotion;
            pub use r_engine_motion::world::physics::terrain::in_motion::REACH;
            pub use r_engine_motion::world::physics::terrain::in_motion::RangesInMotion;
            pub use r_engine_motion::world::physics::terrain::in_motion::UNIT;
            pub use r_engine_motion::world::physics::terrain::in_motion::UNITS;
            pub use r_engine_motion::world::physics::terrain::in_motion::rectangles;
            pub use r_engine_motion::world::physics::terrain::in_motion::unit;
            pub use r_engine_world::world::physics::terrain::in_world;
            pub use r_engine_world::world::physics::terrain::in_world::GroundInWorld;
        }
        pub use r_engine_motion::world::physics::in_motion::angular_stride;
        pub use r_engine_motion::world::physics::in_motion::birth_ticks;
        pub use r_engine_motion::world::physics::in_motion::on_mobile_support;
        pub use r_engine_motion::world::physics::in_motion::set_test_clock;
        pub use r_engine_motion::world::physics::in_motion::step;
        #[allow(unused_imports)] pub(crate) use r_engine_motion::world::physics::in_motion::warn_linked_place_solver;
    }
    pub mod query {
        pub use r_engine_physics::world::query::*;
    }
    pub use r_engine_sound::world::region;
    pub mod sound {
        pub use r_engine_anim::world::sound::in_anim;
        pub use r_engine_anim::world::sound::in_anim::play;
        pub use r_engine_anim::world::sound::in_anim::resume;
        #[allow(unused_imports)] pub(crate) use r_engine_anim::world::sound::in_anim::step;
        pub use r_engine_guiserv::world::sound::in_guiserv;
        pub use r_engine_services::world::sound::in_services;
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
    pub use r_engine_motion::world::in_motion::install;
}
#[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::Options;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::RunContext;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
#[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
#[allow(unused_imports)] pub(crate) use r_engine_engine::emulator::Emulator;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Hooks;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
