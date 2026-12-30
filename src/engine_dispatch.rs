//! Shared instance and service operations called by the VM and simulation.

pub(crate) use r_engine_vm::alloc;
pub mod boot_pack {
    #[cfg(feature = "bundles")]
    pub(crate) use r_engine_project::boot_pack::in_project::has_file;
}
pub(crate) use r_engine_vm::boundary;
pub(crate) use crate::census;
pub(crate) use r_engine_project::client_profile;
pub mod cost {
    pub use r_engine_vm::cost::*;
    #[doc(hidden)]
    pub mod in_services;
    pub use in_services::*;
}
pub(crate) use r_engine_vm::data;
pub mod derived {
    pub(crate) use crate::members::derived::in_anim::add_view;
    pub(crate) use crate::derived::*;
}
pub mod dom {
    pub(crate) use r_engine_vm::dom::in_base::cframe_bits_eq;
    pub(crate) use crate::dom::*;
}
pub(crate) use r_engine_vm::env_track;
pub(crate) use r_engine_project::files;
pub(crate) use r_engine_kinds::in_base;
pub mod instance {
    pub use crate::instance::*;
    #[doc(hidden)]
    pub mod in_services;
    pub(crate) use crate::dispatch::dom::flags;
    pub(crate) use crate::dispatch::instance::in_services::begin_destroy;
    pub(crate) use crate::dispatch::instance::in_services::finish_destroy;
    pub(crate) use crate::dispatch::instance::in_services::new_instance;
    pub(crate) use crate::dispatch::instance::in_services::set_attribute;
    pub(crate) use crate::dispatch::instance::in_services::set_parent;
    pub(crate) use crate::dispatch::instance::in_services::set_parent_unlocked;
    pub(crate) use r_engine_vm::cost::SignalKind;
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    pub(crate) use r_engine_vm::reflection::K;
    pub(crate) use r_engine_vm::reflection::NameId;
    pub(crate) use r_engine_vm::reflection::Reflection;
    pub(crate) use r_engine_vm::scheduler::in_base::JobTarget;
    pub(crate) use r_engine_vm::signal::in_base::SignalId;
    pub(crate) use r_engine_vm::value::Str;
    pub(crate) use r_engine_vm::value::Value;
    pub(crate) use crate::in_engine::Hooks;
    pub(crate) use crate::in_engine::State;
    pub(crate) use r_engine_luacore::instance::in_luacore::Lock;
    pub(crate) use r_engine_luacore::instance::in_luacore::MOVE_SOUNDS;
    pub(crate) use r_engine_luacore::instance::in_luacore::discard_crossing_sounds;
    pub(crate) use r_engine_luacore::instance::in_luacore::parent_rule;
    pub(crate) use crate::playback::instance::in_sound::finish_crossing_sounds;
    pub(crate) use crate::scene::instance::in_world::notify_changed;
    pub(crate) use crate::scene::instance::in_world::notify_changed_hooks;
    pub(crate) use crate::scene::instance::in_world::raw_set;
}
pub mod loopback {
    pub(crate) use crate::loopback::bridge;
    #[doc(hidden)]
    pub mod in_services;
    pub mod lazy;
    pub mod replicate {
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::dom::flags;
        pub(crate) use crate::dispatch::instance as core;
        #[cfg(feature = "bundles")]
        pub(crate) use crate::dispatch::loopback::replicate::in_services::copy_import;
        #[cfg(feature = "bundles")]
        pub(crate) use crate::dispatch::loopback::replicate::in_services::make_whole;
        #[cfg(feature = "bundles")]
        pub(crate) use crate::dispatch::loopback::replicate::in_services::mark_sent;
        pub(crate) use crate::dispatch::loopback::replicate::in_services::property_replicates;
        pub(crate) use crate::dispatch::loopback::replicate::in_services::replicates_in_a_world;
        #[cfg(feature = "bundles")]
        pub(crate) use crate::dispatch::loopback::replicate::in_services::snapshot_import;
        #[cfg(feature = "bundles")]
        pub(crate) use crate::dispatch::loopback::replicate::in_services::take_import;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::ClassId;
        pub(crate) use r_engine_vm::reflection::K;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::reflection::Reflection;
        pub(crate) use r_engine_vm::value::Str;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::in_engine::State;
        pub(crate) use crate::loopback::bridge::Bridge;
        pub(crate) use crate::loopback::bridge::Node;
        pub(crate) use crate::loopback::in_engine::Endpoint;
        pub(crate) use crate::loopback::replicate::in_engine::Change;
        pub(crate) use crate::loopback::replicate::in_engine::Filter;
        pub(crate) use crate::loopback::replicate::in_engine::Withheld;
        #[cfg(feature = "bundles")]
        pub(crate) use crate::loopback::replicate::in_engine::mark;
        #[cfg(feature = "bundles")]
        pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::Hidden;
        pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::NOT_REPLICATED;
        #[cfg(feature = "bundles")]
        pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::To;
        pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::Told;
        pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::WITH_THE_WHOLE;
    }
    pub mod sendable {
        #[cfg(feature = "bundles")]
        pub(crate) use crate::loopback::sendable::in_engine::Making;
        #[cfg(feature = "bundles")]
        pub(crate) use crate::loopback::sendable::in_engine::SMsg;
    }
    pub mod wire {
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::loopback::wire::in_services::portable_attribute;
        pub(crate) use crate::dispatch::loopback::wire::in_services::portable_property;
        pub(crate) use r_engine_kinds::loopback::wire::in_kinds::Wire;
    }
    pub(crate) use crate::dispatch::loopback::in_services::is_copy;
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    pub(crate) use crate::in_engine::Engine;
    #[cfg(feature = "bundles")]
    pub(crate) use crate::loopback::bridge::Bridge;
    pub(crate) use crate::loopback::in_engine::Endpoint;
    pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
}
pub mod lua {
    pub use crate::lua::*;
    pub mod actors {
        pub use crate::runtime::lua::actors::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use crate::dispatch::lua::actors::in_services::parallel_point;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use r_engine_kinds::lua::actors::in_kinds::Work;
    }
    pub mod arguments {
        pub(crate) use crate::members::lua::arguments::in_anim;
        pub(crate) use crate::runtime::lua::arguments::in_script::Signature;
        pub(crate) use crate::runtime::lua::arguments::in_script::signature;
    }
    pub mod bindable {
        pub use crate::runtime::lua::bindable::*;
        #[doc(hidden)]
        pub mod in_services;

        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::runtime::lua::bindable::in_script::CallbackThreads;
        pub(crate) use crate::runtime::lua::bindable::in_script::ensure_callback_threads;
        pub(crate) use crate::runtime::lua::bindable::in_script::keep_returned_thread;
    }
    pub mod cfunction;
    pub mod convert {
        pub(crate) use crate::runtime::lua::convert::in_script::to_lua;
        pub(crate) use crate::lua::convert::*;
    }
    pub mod curve_keys;
    pub use crate::runtime::lua::float_mode;
    pub mod globals {
        pub(crate) use crate::lua::globals::in_engine;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::instance as core;
        pub(crate) use crate::dispatch::lua::globals::in_services::handler_ran;
        pub(crate) use crate::dispatch::lua::globals::in_services::handler_thread;
        pub(crate) use crate::dispatch::lua::globals::in_services::memory_category_from;
        pub(crate) use crate::dispatch::lua::globals::in_services::missing_child;
        pub(crate) use crate::dispatch::lua::globals::in_services::reuse_thread;
        pub(crate) use crate::dispatch::lua::globals::in_services::take_starter_settings;
        pub(crate) use crate::dispatch::lua::instance;
        pub(crate) use crate::dispatch::scheduler;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::lua::globals::in_engine::Call;
        pub(crate) use r_engine_kinds::lua::globals::in_kinds::MEMORY_CATEGORIES_SET;
        pub(crate) use r_engine_kinds::lua::globals::in_kinds::memory_categories_set;
    }
    #[doc(hidden)]
    pub mod in_services;
    pub mod instance {
        #[doc(hidden)]
        pub mod in_services;
        /// Precomputed flags and prices for a script property write on a `(ClassId, NameId)` pair (cached inside `raw::Member` so
        /// plain writes skip class-name hashing, string property matches and unrelated special-case checks).
        #[doc(hidden)]
        pub mod write_flags;
        pub(crate) use crate::dispatch::dom::flags;
        pub(crate) use crate::dispatch::instance as core;
        pub(crate) use crate::dispatch::lua::convert;
        pub(crate) use crate::dispatch::lua::instance::in_services::clone;
        pub(crate) use crate::dispatch::lua::instance::in_services::destroy;
        pub(crate) use crate::dispatch::lua::instance::in_services::find_first_child;
        pub(crate) use crate::dispatch::lua::instance::in_services::fire_immediate;
        pub(crate) use crate::dispatch::lua::instance::in_services::fire_immediate_costing;
        pub(crate) use crate::dispatch::lua::instance::in_services::full_name;
        pub(crate) use crate::dispatch::lua::instance::in_services::get;
        pub(crate) use crate::dispatch::lua::instance::in_services::materialize;
        pub(crate) use crate::dispatch::lua::instance::in_services::not_a_member_message;
        pub(crate) use crate::dispatch::lua::instance::in_services::pivot_cold;
        pub(crate) use crate::dispatch::lua::instance::in_services::reached;
        pub(crate) use crate::dispatch::lua::instance::in_services::refused_named;
        pub(crate) use crate::dispatch::lua::instance::in_services::reveal_bundle;
        pub(crate) use crate::dispatch::lua::instance::in_services::set_parent;
        pub(crate) use crate::dispatch::lua::instance::in_services::stored_cframe;
        pub(crate) use crate::dispatch::lua::instance::in_services::write_plan;
        pub(crate) use crate::dispatch::lua::raw;
        pub(crate) use crate::dispatch::lua::thread_safety;
        pub(crate) use crate::dispatch::project;
        pub(crate) use crate::dispatch::scheduler;
        pub(crate) use crate::members::lua::instance::in_anim::read_property;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::ClassId;
        pub(crate) use r_engine_vm::reflection::K;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::value::Str;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::in_engine::State;
        pub(crate) use crate::lua::Args;
        pub(crate) use crate::lua::instance_value;
        pub(crate) use crate::lua::signal_value;
        pub(crate) use crate::lua::typeof_value;
        pub(crate) use r_engine_luacore::instance::in_luacore::Member;
        pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise_at_caller;
        pub(crate) use r_engine_luacore::lua::instance::in_luacore::EMPTY_WRITE_PLAN;
        pub(crate) use r_engine_luacore::lua::instance::in_luacore::WritePlan;
        pub(crate) use crate::playback::lua::instance::in_sound::set_property;
    }
    pub mod listed_members;
    pub mod loading {
        pub use crate::runtime::lua::loading::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::lua::modules;
        pub(crate) use crate::dispatch::scheduler;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::lua::Args;
        pub(crate) use r_engine_luacore::lua::in_luacore::Ret;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        pub(crate) use r_engine_luacore::lua::in_luacore::values;
    }
    pub mod modules {
        pub use crate::runtime::lua::modules::*;
        pub mod aliases {
            pub use crate::runtime::lua::modules::aliases::*;
            #[doc(hidden)]
            pub mod in_services;
            pub(crate) use crate::dispatch::lua::modules::aliases::in_services::find;
            pub(crate) use crate::dispatch::lua::modules::aliases::in_services::resolve_value;
            pub(crate) use r_engine_vm::dom::in_base::InstanceId;
            pub(crate) use crate::in_engine::Engine;
        }
        #[doc(hidden)]
        pub mod in_services;
        pub mod store {
            pub(crate) use r_engine_kinds::lua::modules::store::*;
            pub(crate) use crate::runtime::lua::modules::store::in_script::bjson_to_lua;
            pub(crate) use crate::runtime::lua::modules::store::in_script::for_engine;
        }
        pub(crate) use crate::dispatch::dom::flags;
        pub(crate) use crate::dispatch::lua::instance::in_services::materialize;
        pub(crate) use crate::dispatch::lua::modules::in_services::compile_for_loadmodule;
        pub(crate) use crate::dispatch::lua::modules::in_services::compile_in;
        pub(crate) use crate::dispatch::lua::modules::in_services::load_json_loadmodule;
        pub(crate) use crate::dispatch::lua::modules::in_services::walk;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::K;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::lua::instance_value;
        pub(crate) use crate::lua::modules::in_engine::finish;
        pub(crate) use crate::lua::modules::in_engine::note_read;
        pub(crate) use crate::lua::raw::instance_of_ud;
        pub(crate) use r_engine_kinds::lua::modules::in_kinds::JSON_RUNS_SOURCE;
        pub(crate) use r_engine_kinds::lua::modules::in_kinds::LOAD_FAILED;
        pub(crate) use r_engine_kinds::lua::modules::in_kinds::Record;
        pub(crate) use r_engine_kinds::lua::modules::in_kinds::Status;
        pub(crate) use r_engine_project::lua::modules::store::in_project::StoredBytes;
    }
    pub mod raw {
        pub use crate::lua::raw::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::dom::flags;
        pub(crate) use crate::dispatch::instance as core;
        pub(crate) use crate::dispatch::lua::raw::in_services::charge_luau_value_call;
        pub(crate) use crate::dispatch::lua::raw::in_services::charge_value_call;
        pub(crate) use crate::dispatch::lua::raw::in_services::remember_index_function;
        pub(crate) use crate::dispatch::lua::raw::in_services::reveal_stack_arguments;
        pub(crate) use crate::dispatch::lua::raw::in_services::set_table_namecall;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::ClassId;
        pub(crate) use r_engine_vm::reflection::K;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::in_engine::State;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::BridgeSlot;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::EMPTY_MEMBER;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::ENTRY_VALUE;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::Member;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::NAMECALLED;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::Out;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::REGISTRY;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::Read;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::Write;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::arg_bytes;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::base_method;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::guard;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::member_ic_key;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::member_ic_slot;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::namecalled;
        pub(crate) use r_engine_luacore::lua::raw::in_luacore::push_bytes;
    }
    pub mod refs {
        pub(crate) use crate::lua::refs::in_engine::admit;
        pub(crate) use r_engine_luacore::lua::refs::*;
    }
    pub use crate::runtime::lua::sides;
    pub mod stand_ins {
        pub(crate) use crate::members::lua::stand_ins::in_anim;
        pub(crate) use crate::lua::stand_ins::*;
        pub(crate) use crate::runtime::lua::stand_ins::in_script;
    }
    pub mod stubs {
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::lua::stubs::in_services::auto_load;
        pub(crate) use crate::dispatch::lua::stubs::in_services::events_leave;
        pub(crate) use crate::dispatch::lua::stubs::in_services::leaving_events;
        pub(crate) use crate::dispatch::lua::stubs::in_services::kept_cloned;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::lua::instance_value;
        pub(crate) use crate::playback::lua::stubs::in_sound::STUBS;
    }
    pub(crate) use crate::runtime::lua::thread_safety;
    pub mod types {
        pub use crate::runtime::lua::types::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::lua::types::in_services::random_constructor;
        pub(crate) use r_engine_vm::reflection::EnumItemId;
        pub(crate) use r_engine_vm::value::ContentValue;
        pub(crate) use r_engine_vm::value::FontValue;
        pub(crate) use r_engine_vm::value::Str;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::lua::Args;
        pub(crate) use crate::lua::typeof_value;
        pub(crate) use r_engine_kinds::lua::types::in_kinds::TWO32;
        pub(crate) use r_engine_luacore::lua::cfunction::in_luacore::Kind::Library;
        pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        pub(crate) use r_engine_luacore::lua::in_luacore::lock_metatable;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise_at_caller;
    }
    pub use crate::runtime::lua::users;
    pub mod vms {
        pub use crate::runtime::lua::vms::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::lua::vms::in_services::studio_globals;
        pub(crate) use crate::in_engine::Engine;
    }
    pub(crate) use crate::dispatch::lua::cfunction::over_rust as named;
    pub(crate) use crate::dispatch::lua::in_services::library_function;
    pub(crate) use crate::dispatch::lua::in_services::wrapped;
    pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_fn;
    pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_unit;
    pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_val;
    pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_val2;
}
pub mod luau_profile {
    pub(crate) use crate::luau_profile::in_engine::ApiCall;
    pub(crate) use crate::luau_profile::in_engine::engine_step;
}
pub mod meshes_collision {
    pub(crate) use crate::meshes_collision::in_engine::receive;
    pub(crate) use crate::spatial::meshes_collision::in_physics::binding;
}
pub(crate) use r_engine_vm::microprofile;
pub mod mount {
    #[doc(hidden)]
    pub mod in_services;
    pub(crate) use crate::dispatch::project;
    pub(crate) use crate::dispatch::services;
    pub(crate) use crate::in_engine::Engine;
    pub(crate) use crate::mount::in_engine::DomTemplate;
    pub(crate) use crate::mount::in_engine::Mounting;
    pub(crate) use r_engine_project::mount::in_project::Project;
    pub(crate) use r_engine_project::mount::in_project::ProjectSpec;
}
#[cfg(feature = "bundles")]
pub(crate) use r_engine_vm::output;
pub(crate) use r_engine_vm::profile;
pub mod profiler {
    pub(crate) use crate::profiler::*;
    pub(crate) use r_engine_vm::profiler::attribution;
}
pub mod project {
    pub use crate::project::in_engine;
    pub use r_engine_kinds::project::in_kinds;
    pub use r_engine_project::project::*;
    pub use r_engine_kinds::project::received;
    pub use crate::project::dom_enum_value;
    #[doc(hidden)]
    pub mod in_services;
    #[cfg(feature = "bundles")]
    pub mod model_assets {
        pub use r_engine_project::project::model_assets::*;
        pub use crate::project::model_assets::conversion_digest;
        pub use crate::members::project::model_assets::in_anim;
        pub use crate::project::model_assets::in_engine;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::dom::flags;
        pub(crate) use crate::dispatch::instance as core;
        pub use crate::dispatch::project::model_assets::in_services::before_child;
        pub use crate::dispatch::project::model_assets::in_services::before_leaving;
        pub use crate::dispatch::project::model_assets::in_services::before_parent;
        pub use crate::dispatch::project::model_assets::in_services::import_tagged;
        pub use crate::dispatch::project::model_assets::in_services::materialize;
        pub use crate::dispatch::project::model_assets::in_services::mount;
        pub use crate::dispatch::project::model_assets::in_services::requested;
        pub use crate::dispatch::project::model_assets::in_services::reveal;
        pub(crate) use crate::dispatch::services;
        pub use crate::members::project::model_assets::in_anim::fetching_asset;
        pub use crate::members::project::model_assets::in_anim::load_asset;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::K;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::value::Str;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::in_engine::State;
        pub use crate::project::model_assets::in_engine::BundleStore;
        pub use crate::project::model_assets::in_engine::Decoding;
        pub use crate::project::model_assets::in_engine::LoadedPlan;
        pub use crate::project::model_assets::in_engine::LoadedPlans;
        pub use crate::project::model_assets::in_engine::ModelAssets;
        pub use crate::project::model_assets::in_engine::alias_source;
        pub(crate) use crate::project::model_assets::in_engine::clear_root;
        pub use crate::project::model_assets::in_engine::convert_file;
        pub use crate::project::model_assets::in_engine::converted_key;
        pub use crate::project::model_assets::in_engine::folder;
        pub use crate::project::model_assets::in_engine::forget_stale_bundles;
        pub(crate) use crate::project::model_assets::in_engine::import_from;
        pub(crate) use crate::project::model_assets::in_engine::import_from_plans;
        pub(crate) use crate::project::model_assets::in_engine::import_root;
        pub(crate) use crate::project::model_assets::in_engine::import_root_plans;
        pub(crate) use crate::project::model_assets::in_engine::install;
        pub use crate::project::model_assets::in_engine::keep;
        pub use crate::project::model_assets::in_engine::keep_bundles;
        pub use crate::project::model_assets::in_engine::keep_bundles_in;
        pub use crate::project::model_assets::in_engine::kept_plan;
        pub(crate) use crate::project::model_assets::in_engine::kept_unless_noted;
        pub use crate::project::model_assets::in_engine::loaded_key;
        pub use crate::project::model_assets::in_engine::loaded_plan;
        pub(crate) use crate::project::model_assets::in_engine::made_here;
        pub(crate) use crate::project::model_assets::in_engine::mark_above;
        pub use crate::project::model_assets::in_engine::place_all;
        pub(crate) use crate::project::model_assets::in_engine::plan_for;
        pub(crate) use crate::project::model_assets::in_engine::plans_in_order;
        pub use crate::project::model_assets::in_engine::prepare_ahead;
        pub use crate::project::model_assets::in_engine::read_plan;
        pub use crate::project::model_assets::in_engine::remember;
        pub(crate) use crate::project::model_assets::in_engine::root_plans;
        pub use crate::project::model_assets::in_engine::share_aliases;
        pub use crate::project::model_assets::in_engine::stop;
        pub(crate) use crate::project::model_assets::in_engine::tagged_waiting;
        pub use crate::project::model_assets::in_engine::tags_for;
        pub use crate::project::model_assets::in_engine::take_aliases;
        pub use crate::project::model_assets::in_engine::warm;
        pub(crate) use r_engine_project::project::ModelAssetsOverride;
        pub(crate) use r_engine_project::project::project_setting;
        pub(crate) use rustc_hash::FxHashMap;
        pub(crate) use rustc_hash::FxHashSet;
        pub(crate) use std::path::Path;
        pub(crate) use std::path::PathBuf;
    }
    pub mod plan {
        pub use crate::project::plan::*;
        pub mod codec {
            pub use crate::project::plan::codec::in_engine;
            pub use r_engine_project::project::plan::codec::*;
        }
    }
    pub use crate::dispatch::project::in_services::Prescan;
    pub use crate::dispatch::project::in_services::materialize_deep;
    pub use crate::dispatch::project::in_services::mount_at;
    pub use crate::dispatch::project::in_services::mount_at_with_node;
    pub use crate::dispatch::project::in_services::mount_layout_root;
    pub use crate::dispatch::project::in_services::mount_place_content;
    pub use crate::dispatch::project::in_services::mount_subtree;
    pub(crate) use crate::in_engine::Engine;
    pub use crate::project::in_engine::ProjectState;
    pub use crate::project::in_engine::SnapshotPlan;
    pub(crate) use crate::project::in_engine::apply_meta;
    pub(crate) use crate::project::in_engine::apply_node_values;
    pub(crate) use crate::project::in_engine::apply_node_values_as;
    pub use crate::project::in_engine::apply_studio_names;
    pub use crate::project::in_engine::begin_root_listings;
    pub use crate::project::in_engine::bundle_waits;
    pub use crate::project::in_engine::convert_model;
    pub use crate::project::in_engine::end_root_listings;
    pub(crate) use crate::project::in_engine::ensure_child;
    pub use crate::project::in_engine::find_child;
    pub use crate::project::in_engine::find_module_by_path;
    pub(crate) use crate::project::in_engine::in_project;
    pub(crate) use crate::project::in_engine::instantiate_model;
    pub use crate::project::in_engine::instantiate_snapshot;
    pub(crate) use crate::project::in_engine::keep_listing;
    pub(crate) use crate::project::in_engine::last_child;
    pub(crate) use crate::project::in_engine::lighting_given;
    pub(crate) use crate::project::in_engine::listed_target;
    pub use crate::project::in_engine::load_model;
    pub use crate::project::in_engine::load_snapshot;
    pub use crate::project::in_engine::materialize;
    pub(crate) use crate::project::in_engine::mount_beside_service;
    pub(crate) use crate::project::in_engine::mount_child_nodes;
    pub use crate::project::in_engine::mount_children;
    pub(crate) use crate::project::in_engine::mount_directory;
    pub(crate) use crate::project::in_engine::mount_directory_as;
    pub(crate) use crate::project::in_engine::mount_file;
    pub(crate) use crate::project::in_engine::mount_http;
    pub(crate) use crate::project::in_engine::mount_plain_directory_as;
    pub(crate) use crate::project::in_engine::mount_project_node;
    pub use crate::project::in_engine::mount_stand_in_packages;
    pub(crate) use crate::project::in_engine::mounted_plan;
    pub(crate) use crate::project::in_engine::names_made;
    pub(crate) use crate::project::in_engine::nested_project;
    pub(crate) use crate::project::in_engine::note_rojo_id;
    pub use crate::project::in_engine::placeholder_used;
    pub(crate) use crate::project::in_engine::plain_directory_on_service;
    pub(crate) use crate::project::in_engine::read_meta;
    pub(crate) use crate::project::in_engine::read_project_file;
    pub use crate::project::in_engine::rename;
    pub use crate::project::in_engine::repo_path;
    pub use crate::project::in_engine::resolve_rojo_refs;
    pub use crate::project::in_engine::share_studio;
    pub use crate::project::in_engine::snapshot_plan_path;
    pub use crate::project::in_engine::snapshot_service;
    pub use crate::project::in_engine::studio_share;
    pub(crate) use crate::project::in_engine::take_node_class;
    pub(crate) use crate::project::in_engine::take_place_class;
    pub use crate::project::in_engine::take_studio;
    pub use crate::project::in_engine::use_studio_hierarchy;
    pub(crate) use crate::project::in_engine::with_ignored;
    pub use crate::project::plan::LazyImport;
    pub use crate::project::plan::ModelPlan;
    pub use crate::project::plan::PlanProps;
    pub use crate::project::plan::PlanPropsIter;
    pub use crate::project::plan::before_method;
    pub use crate::project::plan::convert_instances;
    pub use crate::project::plan::find_unmade;
    pub use crate::project::plan::materialize_lazy;
    pub use crate::project::plan::materialize_lazy_subtree;
    pub use crate::project::plan::materialize_region;
    pub use r_engine_kinds::project::in_kinds::SPARE_ROOT_LISTINGS;

    pub(crate) use crate::dispatch::dom::flags;
    pub(crate) use crate::dispatch::instance as core;
    pub(crate) use crate::dispatch::services;
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    pub(crate) use r_engine_vm::reflection::ClassId;
    pub(crate) use r_engine_vm::reflection::K;
    pub(crate) use r_engine_vm::reflection::KClass;
    pub(crate) use r_engine_vm::reflection::NameId;
    pub(crate) use r_engine_vm::reflection::Reflection;
    pub(crate) use r_engine_vm::value::Str;
    pub(crate) use r_engine_vm::value::Value;
}
pub(crate) use r_engine_vm::reflection;
pub mod scheduler {
    pub use crate::scheduler::*;
    #[doc(hidden)]
    pub mod in_services;
    pub(crate) use crate::dispatch::profile;
    pub(crate) use crate::dispatch::scheduler::in_services::flush_deferred;
    pub(crate) use crate::dispatch::scheduler::in_services::handler_label;
    pub(crate) use crate::dispatch::scheduler::in_services::run_at_once;
    pub(crate) use crate::members::scheduler::in_anim::child_answers;
    pub(crate) use crate::members::scheduler::in_anim::job_args;
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    pub(crate) use r_engine_vm::scheduler::in_base::DispatchPrice;
    pub(crate) use r_engine_vm::scheduler::in_base::EngineJob;
    pub(crate) use r_engine_vm::scheduler::in_base::Ran;
    pub(crate) use r_engine_vm::scheduler::in_base::Report;
    pub(crate) use r_engine_vm::scheduler::in_base::Rounds;
    pub(crate) use r_engine_vm::scheduler::in_base::end_handler_sample;
    pub(crate) use r_engine_vm::scheduler::in_base::pack_outcome_for;
    pub(crate) use r_engine_vm::signal::in_base::SignalId;
    pub(crate) use r_engine_vm::value::Value;
    pub(crate) use crate::in_engine::Engine;
    pub(crate) use crate::gui_state::scheduler::in_gui::frame_idle;
    pub(crate) use crate::gui_state::scheduler::in_gui::release_render_signals;
    pub(crate) use r_engine_kinds::scheduler::in_kinds::QueuedJob;
    pub(crate) use r_engine_kinds::scheduler::in_kinds::ThreadEnd;
    pub(crate) use crate::spatial::scheduler::in_physics::resumption_point;
}
pub mod scripts {
    pub use crate::scripts::*;
    #[doc(hidden)]
    pub mod in_services;
    pub(crate) use crate::dispatch::scripts::in_services::run_start;
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    pub(crate) use crate::in_engine::Engine;
    pub(crate) use r_engine_luacore::scripts::in_luacore::Pending;
    pub(crate) use r_engine_luacore::scripts::in_luacore::Run;
}
pub mod services;
pub(crate) use crate::gui;
pub(crate) use crate::signal;
pub(crate) use r_engine_vm::sort;
pub mod styles {
    pub(crate) use crate::gui_state::styles::*;
    pub(crate) use crate::gui_state::styles::resolve::pass;
    pub(crate) use crate::gui_state::styles::resolve::pass_pending;
    pub(crate) use crate::gui_state::styles::resolve::pass_ready;
    pub(crate) use crate::gui_state::styles::resolve::state_pass;
}
pub(crate) use r_engine_vm::testing;
pub(crate) use r_engine_vm::timing;
pub(crate) use crate::trace;
pub(crate) use r_engine_vm::value;
pub mod world {
    pub use crate::scene::world::*;
    pub use crate::spatial::world::broadphase;
    pub mod camera {
        pub(crate) use crate::scene::world::camera::*;
        pub(crate) use crate::runtime::world::camera::in_script::cast_name;
    }
    pub mod character_sounds {
        pub use crate::playback::world::character_sounds::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::instance as core;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::scheduler::in_base::Muted;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::world::character_sounds::in_engine::Names;
        pub(crate) use r_engine_kinds::world::character_sounds::in_kinds::Bound;
    }
    pub mod gravity {
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::world::frame;
        pub(crate) use crate::dispatch::world::gravity::in_services::cloned;
        pub(crate) use crate::dispatch::world::gravity::in_services::placed_member;
        pub(crate) use crate::dispatch::world::gravity::in_services::placed_read;
        pub(crate) use crate::dispatch::world::gravity::in_services::placed_read_charged;
        pub(crate) use crate::dispatch::world::joints;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::reflection::Reflection;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::in_engine::State;
        pub(crate) use crate::world::gravity::in_engine::set_body;
        pub(crate) use r_engine_kinds::world::gravity::in_kinds::STALE_STEP;
        pub(crate) use crate::spatial::world::gravity::in_physics::hold_path;
        pub(crate) use crate::scene::world::gravity::in_world::STALE_MOTION;
    }
    pub mod humanoid {
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::world::humanoid::in_services::state_now;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::Reflection;
        pub(crate) use crate::in_engine::State;
        pub(crate) use crate::world::humanoid::in_engine::Names;
        pub(crate) use crate::world::humanoid::in_engine::SWIMMING;
        pub(crate) use r_engine_kinds::world::humanoid::in_kinds::JUMPING;
        pub(crate) use r_engine_kinds::world::humanoid::in_kinds::RUNNING;
    }
    pub mod joints {
        pub(crate) use crate::spatial::world::joints::*;
        pub(crate) use crate::world::joints::in_engine::grid_root;
        pub(crate) use crate::world::joints::in_engine::is_anchored;
        pub(crate) use crate::world::joints::in_engine::link_count;
        pub(crate) use crate::scene::world::joints::in_world::reparented;
    }
    pub mod ownership {
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::world::joints;
        pub(crate) use crate::dispatch::world::ownership::in_services::buffer_write;
        pub(crate) use crate::dispatch::world::ownership::in_services::keeps_own_motion;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use crate::in_engine::Engine;
        pub(crate) use crate::in_engine::State;
    }
    pub mod parts {
        pub use crate::scene::world::parts::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::dispatch::world::joints;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use crate::in_engine::Engine;
    }
    pub mod physics {
        pub use crate::world::physics::*;
        pub mod events {
            #[doc(hidden)]
            pub mod in_services;
            pub(crate) use crate::dispatch::world::joints;
            pub(crate) use crate::dispatch::world::physics::events::in_services::withdraw_tree;
            pub(crate) use crate::dispatch::world::physics::events::in_services::workspace_crossing;
            pub(crate) use r_engine_vm::dom::in_base::InstanceId;
            pub(crate) use r_engine_vm::reflection::Reflection;
            pub(crate) use crate::in_engine::State;
        }
        pub mod humanoid {
            pub mod scale {
                pub(crate) use r_engine_kinds::world::physics::humanoid::scale::in_kinds;
                #[doc(hidden)]
                pub mod in_services;
                pub(crate) use r_engine_vm::dom::in_base::InstanceId;
                pub(crate) use crate::in_engine::Engine;
                pub(crate) use crate::in_engine::State;
            }
        }
    }
    pub use crate::spatial::world::query;
    pub mod sound {
        pub(crate) use crate::playback::world::sound::*;
        pub(crate) use crate::world::sound::in_engine::copy_read;
    }
    pub(crate) use crate::world::in_engine::model_pivot;
    pub use crate::world::in_engine::world_root_of;
}
pub(crate) use r_engine_vm::dom::in_base::InstanceId;
pub(crate) use r_engine_vm::in_base::LogLine;
pub(crate) use r_engine_kinds::in_base::Options;
pub(crate) use r_engine_vm::in_base::RunContext;
pub(crate) use r_engine_vm::in_base::ScriptError;
pub(crate) use r_engine_vm::in_base::is_standalone;
pub(crate) use r_engine_vm::reflection::ClassId;
pub(crate) use r_engine_vm::reflection::K;
pub(crate) use r_engine_vm::reflection::NameId;
pub(crate) use r_engine_vm::reflection::Reflection;
pub(crate) use r_engine_vm::value::Value;
pub(crate) use crate::in_engine::Engine;
pub(crate) use crate::in_engine::Hooks;
pub(crate) use crate::in_engine::State;
