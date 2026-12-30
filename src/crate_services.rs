//! The crate r-engine-services, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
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
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::animation::curve;
        pub use crate::animation::curves::in_services::install;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        #[allow(unused_imports)] pub(crate) use r_engine_anim::animation::keys::MarkerKey;
        #[allow(unused_imports)] pub(crate) use r_engine_anim::lua::curve_keys::in_anim::LRotationCurveKey;
        #[allow(unused_imports)] pub(crate) use r_engine_anim::services::in_anim::method;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::Behaviors;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::values;
    }
    #[doc(hidden)]
    pub mod in_services;
    pub mod members {
        pub use r_engine_anim::animation::members::*;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::animation::members::in_services::install;
        #[allow(unused_imports)] pub(crate) use r_engine_anim::services::in_anim::method;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::Behaviors;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::none;
    }
    pub mod source {
        pub use r_engine_anim::animation::source::*;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::animation::clip;
        pub use crate::animation::source::in_services::animation_clip;
        pub use crate::animation::source::in_services::sequence;
        #[allow(unused_imports)] pub(crate) use crate::content_id;
        #[allow(unused_imports)] pub(crate) use r_engine_anim::animation::clip::Tree;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::plan::ModelPlan;
    }
    pub use crate::animation::in_services::arrivals;
    #[allow(unused_imports)] pub(crate) use crate::animation::in_services::fetched;
    pub use crate::animation::in_services::install;
    #[allow(unused_imports)] pub(crate) use crate::animation::in_services::load_engine_track;
    pub use crate::animation::in_services::step;
    #[allow(unused_imports)] pub(crate) use crate::instance as core;
    #[allow(unused_imports)] pub(crate) use r_engine_anim::animation::clip::priority_rank;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::in_base::ScriptError;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::Args;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
}
pub mod boot_pack {
    pub use r_engine_kinds::boot_pack::*;
    #[allow(unused_imports)] pub(crate) use r_engine_project::boot_pack::in_project::has_file;
}
pub use r_engine_base::boundary;
pub mod census {
    pub use r_engine_engine::census::*;
}
pub use r_engine_base::client_profile;
pub use r_engine_base::content_id;
pub mod cost {
    pub use r_engine_anim::cost::read_property_extra;
    pub use r_engine_base::cost::*;
    #[doc(hidden)]
    pub mod in_services;
    pub use in_services::*;
}
pub use r_engine_base::data;
pub mod derived {
    pub use r_engine_anim::derived::in_anim;
    pub use r_engine_anim::derived::in_anim::add_view;
    pub use r_engine_engine::derived::*;
    pub use r_engine_world::derived::in_world;
}
pub mod dom {
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::cframe_bits_eq;
    pub use r_engine_engine::dom::*;
    pub use r_engine_world::dom::in_world;
}
pub mod editable {
    pub use r_engine_engine::editable::*;
}
pub mod emulator {
    pub use r_engine_engine::emulator::*;
    #[doc(hidden)]
    pub mod in_services;
    pub use crate::emulator::in_services::EmulatorInServices;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::globals::in_engine::Call;
}
pub use r_engine_base::env_track;
pub mod fetches {
    pub use r_engine_engine::fetches::*;
    #[doc(hidden)]
    pub mod in_services;
    pub use crate::fetches::in_services::give;
    pub use crate::fetches::in_services::take;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
}
pub use r_engine_base::files;
pub mod gui {
    pub use r_engine_gui::gui::*;
    pub mod hit {
        pub use r_engine_gui::gui::hit::*;
        #[allow(unused_imports)] pub(crate) use r_engine_gui::gui::hit::world::Distances;
    }
    #[doc(hidden)]
    pub mod in_services;
    pub mod layout {
        pub use r_engine_engine::gui::layout::*;
        pub use r_engine_gui::gui::layout::in_gui;
        pub mod install {
            pub use r_engine_gui::gui::layout::install::*;
            #[doc(hidden)]
            pub mod in_services;
            pub use crate::gui::layout::install::in_services::install;
            pub use crate::gui::layout::install::in_services::install_server;
            #[allow(unused_imports)] pub(crate) use crate::gui::layout::install::in_services::lazy_parent;
            #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
            #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
            #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
            #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
            #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::GetterFn;
        }
        pub mod pages {
            pub use r_engine_gui::gui::layout::pages::*;
            #[doc(hidden)]
            pub mod in_services;
            #[allow(unused_imports)] pub(crate) use crate::gui::layout::pages::in_services::install;
            #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
            #[allow(unused_imports)] pub(crate) use r_engine_gui::gui::layout::install::pages;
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
        pub use crate::gui::layout::install::in_services::install;
        pub use crate::gui::layout::install::in_services::install_server;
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
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::gui::layout::ids::Ids;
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
    pub use crate::gui::in_services::install;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
}
pub use r_engine_anim::images;
pub use r_engine_anim::in_anim;
pub use r_engine_base::hostcall;
pub use r_engine_base::in_base;
pub use r_engine_engine::in_engine;
pub mod instance {
    pub use r_engine_engine::instance::*;
    pub use r_engine_gui::instance::in_gui;
    #[doc(hidden)]
    pub mod in_services;
    #[allow(unused_imports)] pub(crate) use crate::dom::flags;
    pub use crate::instance::in_services::add_tag;
    pub use crate::instance::in_services::begin_destroy;
    pub use crate::instance::in_services::finish_destroy;
    pub use crate::instance::in_services::new_instance;
    pub use crate::instance::in_services::remove_tag;
    pub use crate::instance::in_services::set_attribute;
    pub use crate::instance::in_services::set_parent;
    #[allow(unused_imports)] pub(crate) use crate::instance::in_services::set_parent_unlocked;
    #[allow(unused_imports)] pub(crate) use r_engine_base::cost::SignalKind;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::JobTarget;
    #[allow(unused_imports)] pub(crate) use r_engine_base::signal::in_base::SignalId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Hooks;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
    pub use r_engine_gui::instance::in_gui::property_signal;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::instance::in_luacore::Lock;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::instance::in_luacore::MOVE_SOUNDS;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::instance::in_luacore::discard_crossing_sounds;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::instance::in_luacore::parent_rule;
    pub use r_engine_sound::instance::in_sound;
    #[allow(unused_imports)] pub(crate) use r_engine_sound::instance::in_sound::finish_crossing_sounds;
    pub use r_engine_world::instance::in_world;
    pub use r_engine_world::instance::in_world::notify_changed;
    #[allow(unused_imports)] pub(crate) use r_engine_world::instance::in_world::notify_changed_hooks;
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
    #[doc(hidden)]
    pub mod in_services;
    pub mod lazy;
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
        pub use r_engine_kinds::loopback::replicate::in_kinds;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::dom::flags;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_services::copy_import;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_services::make_whole;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_services::mark_sent;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_services::property_replicates;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_services::replicates_in_a_world;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_services::snapshot_import;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_services::take_import;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::bridge::Bridge;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::bridge::Node;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::in_engine::Endpoint;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::replicate::in_engine::Change;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::replicate::in_engine::Filter;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::replicate::in_engine::Withheld;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::replicate::in_engine::mark;
        pub use r_engine_engine::loopback::replicate::streaming;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::Hidden;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::NOT_REPLICATED;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::To;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::Told;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::WITH_THE_WHOLE;
    }
    pub mod sendable {
        pub use r_engine_engine::loopback::sendable::in_engine;
        pub use r_engine_engine::loopback::sendable::in_engine::Making;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::sendable::in_engine::SMsg;
        pub use r_engine_kinds::loopback::sendable::*;
    }
    pub mod thread {
        pub use r_engine_engine::loopback::thread::*;
    }
    pub mod wire {
        pub use r_engine_anim::loopback::wire::in_anim;
        pub use r_engine_kinds::loopback::wire::in_kinds;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::loopback::wire::in_services::portable_attribute;
        #[allow(unused_imports)] pub(crate) use crate::loopback::wire::in_services::portable_property;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::wire::in_kinds::Wire;
    }
    #[allow(unused_imports)] pub(crate) use crate::loopback::in_services::is_copy;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::bridge::Bridge;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::loopback::in_engine::Endpoint;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
}
pub mod lua {
    pub use r_engine_engine::lua::*;
    pub mod actors {
        pub use r_engine_anim::lua::actors::in_anim;
        pub use r_engine_script::lua::actors::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use crate::lua::actors::in_services::parallel_point;
        pub use r_engine_anim::lua::actors::in_anim::install;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::lua::actors::in_kinds::Work;
    }
    pub mod arguments {
        pub use r_engine_anim::lua::arguments::in_anim;
        pub use r_engine_engine::lua::arguments::in_engine;
        pub use r_engine_engine::lua::arguments::in_engine::is_datatype;
        pub use r_engine_kinds::lua::arguments::in_kinds;
        pub use r_engine_luacore::lua::arguments::*;
        pub use r_engine_script::lua::arguments::in_script;
        pub use r_engine_script::lua::arguments::in_script::Signature;
        #[allow(unused_imports)] pub(crate) use r_engine_script::lua::arguments::in_script::cast_name;
        pub use r_engine_script::lua::arguments::in_script::signature;
    }
    pub mod bindable {
        pub use r_engine_anim::lua::bindable::*;
        #[doc(hidden)]
        pub mod in_services;
        
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_script::lua::bindable::in_script::CallbackThreads;
        #[allow(unused_imports)] pub(crate) use r_engine_script::lua::bindable::in_script::ensure_callback_threads;
        #[allow(unused_imports)] pub(crate) use r_engine_script::lua::bindable::in_script::keep_returned_thread;
        #[allow(unused_imports)] pub(crate) use r_engine_script::lua::bindable::in_script::key_name;
    }
    pub mod builtins {
        pub use r_engine_script::lua::builtins::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use crate::lua::builtins::in_services::coroutine_function;
        pub use crate::lua::builtins::in_services::output_function;
        #[allow(unused_imports)] pub(crate) use crate::lua::builtins::in_services::require_function;
        #[allow(unused_imports)] pub(crate) use crate::lua::cfunction;
    }
    pub mod cfunction;
    pub mod convert {
        pub use r_engine_anim::lua::convert::in_anim;
        pub use r_engine_anim::lua::convert::in_anim::to_lua;
        pub use r_engine_engine::lua::convert::*;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::convert::in_luacore::leading_number;
    }
    pub mod curve_keys;
    pub mod float_mode {
        pub use r_engine_script::lua::float_mode::*;
    }
    pub mod globals {
        pub use r_engine_engine::lua::globals::in_engine;
        pub use r_engine_kinds::lua::globals::in_kinds;
        pub use r_engine_script::lua::globals::in_script;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        #[allow(unused_imports)] pub(crate) use crate::lua::globals::in_services::handler_ran;
        #[allow(unused_imports)] pub(crate) use crate::lua::globals::in_services::handler_thread;
        #[allow(unused_imports)] pub(crate) use crate::lua::globals::in_services::memory_category_from;
        #[allow(unused_imports)] pub(crate) use crate::lua::globals::in_services::missing_child;
        #[allow(unused_imports)] pub(crate) use crate::lua::globals::in_services::reuse_thread;
        #[allow(unused_imports)] pub(crate) use crate::lua::globals::in_services::take_starter_settings;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance;
        #[allow(unused_imports)] pub(crate) use crate::scheduler;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::globals::in_engine::Call;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::lua::globals::in_kinds::MEMORY_CATEGORIES_SET;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::lua::globals::in_kinds::memory_categories_set;
    }
    #[doc(hidden)]
    pub mod in_services;
    pub mod instance {
        pub use r_engine_anim::lua::instance::in_anim;
        pub use r_engine_luacore::lua::instance::in_luacore;
        #[doc(hidden)]
        pub mod in_services;
        pub use r_engine_sound::lua::instance::in_sound;
        /// Precomputed flags and prices for a script property write on a `(ClassId, NameId)` pair (cached inside `raw::Member` so
        /// plain writes skip class-name hashing, string property matches and unrelated special-case checks).
        #[doc(hidden)]
        pub mod write_flags;
        #[allow(unused_imports)] pub(crate) use crate::dom::flags;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        #[allow(unused_imports)] pub(crate) use crate::lua::convert;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::clone;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::destroy;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::find_first_child;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::fire_immediate;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::fire_immediate_costing;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::full_name;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::get;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::materialize;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::not_a_member_message;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::object_arg;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::pivot_cold;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::reached;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::refused_named;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::reveal_bundle;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::set_parent;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::stored_cframe;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::write_plan;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::write_source;
        #[allow(unused_imports)] pub(crate) use crate::lua::raw;
        #[allow(unused_imports)] pub(crate) use crate::lua::thread_safety;
        #[allow(unused_imports)] pub(crate) use crate::project;
        #[allow(unused_imports)] pub(crate) use crate::scheduler;
        #[allow(unused_imports)] pub(crate) use r_engine_anim::lua::instance::in_anim::read_property;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::Args;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::instance_value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::signal_value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::typeof_value;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::instance::in_luacore::Member;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise_at_caller;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::instance::in_luacore::EMPTY_WRITE_PLAN;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::instance::in_luacore::WritePlan;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::lua::instance::in_sound::set_property;
    }
    pub use r_engine_script::lua::leaks;
    pub use r_engine_script::lua::light_keys;
    pub mod listed_members;
    pub mod loading {
        pub use r_engine_script::lua::loading::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use crate::lua::loading::in_services::loadmodule;
        #[allow(unused_imports)] pub(crate) use crate::lua::modules;
        #[allow(unused_imports)] pub(crate) use crate::scheduler;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::Args;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Ret;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::values;
    }
    pub mod modules {
        pub use r_engine_script::lua::modules::*;
        pub mod aliases {
            pub use r_engine_script::lua::modules::aliases::*;
            #[doc(hidden)]
            pub mod in_services;
            #[allow(unused_imports)] pub(crate) use crate::lua::modules::aliases::in_services::find;
            #[allow(unused_imports)] pub(crate) use crate::lua::modules::aliases::in_services::resolve_value;
            #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
            #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        }
        #[doc(hidden)]
        pub mod in_services;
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
        #[allow(unused_imports)] pub(crate) use crate::dom::flags;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_services::materialize;
        pub use crate::lua::modules::in_services::compile_for_loadmodule;
        pub use crate::lua::modules::in_services::compile_in;
        pub use crate::lua::modules::in_services::compile_named;
        pub use crate::lua::modules::in_services::environment;
        pub use crate::lua::modules::in_services::environment_in;
        pub use crate::lua::modules::in_services::environment_with;
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_services::load_json_loadmodule;
        pub use crate::lua::modules::in_services::require_begin;
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_services::walk;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::instance_value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::modules::in_engine::finish;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::modules::in_engine::note_read;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::raw::instance_of_ud;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::lua::modules::in_kinds::JSON_RUNS_SOURCE;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::lua::modules::in_kinds::LOAD_FAILED;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::lua::modules::in_kinds::Record;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::lua::modules::in_kinds::Status;
        #[allow(unused_imports)] pub(crate) use r_engine_project::lua::modules::store::in_project::StoredBytes;
    }
    pub use r_engine_script::lua::normalize;
    pub mod raw {
        pub use r_engine_engine::lua::raw::*;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::dom::flags;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        #[allow(unused_imports)] pub(crate) use crate::lua::raw::in_services::charge_luau_value_call;
        #[allow(unused_imports)] pub(crate) use crate::lua::raw::in_services::charge_value_call;
        pub use crate::lua::raw::in_services::instance_new_function;
        pub use crate::lua::raw::in_services::remember_index_function;
        #[allow(unused_imports)] pub(crate) use crate::lua::raw::in_services::reveal_stack_arguments;
        pub use crate::lua::raw::in_services::set_table_namecall;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::BridgeSlot;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::EMPTY_MEMBER;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::ENTRY_VALUE;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::Member;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::NAMECALLED;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::Out;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::REGISTRY;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::Read;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::Write;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::arg_bytes;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::base_method;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::guard;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::member_ic_key;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::member_ic_slot;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::namecalled;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::raw::in_luacore::push_bytes;
    }
    pub mod refs {
        pub use r_engine_engine::lua::refs::in_engine;
        pub use r_engine_engine::lua::refs::in_engine::admit;
        pub use r_engine_engine::lua::refs::in_engine::at_capacity;
        pub use r_engine_luacore::lua::refs::*;
    }
    pub mod secret {
        pub use r_engine_script::lua::secret::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use crate::lua::secret::in_services::register;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::typeof_value;
    }
    pub mod shared_table {
        pub use r_engine_anim::lua::shared_table::in_anim;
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
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::lua::stubs::in_services::auto_load;
        #[allow(unused_imports)] pub(crate) use crate::lua::stubs::in_services::events_leave;
        #[allow(unused_imports)] pub(crate) use crate::lua::stubs::in_services::leaving_events;
        #[allow(unused_imports)] pub(crate) use crate::lua::stubs::in_services::kept_cloned;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::instance_value;
        pub use r_engine_sound::lua::stubs::in_sound;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::lua::stubs::in_sound::STUBS;
    }
    pub use r_engine_script::lua::thread_safety;
    pub mod types {
        pub use r_engine_script::lua::types::*;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::lua::types::in_services::random_constructor;
        #[allow(unused_imports)] pub(crate) use crate::lua::types::in_services::read_only_members;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::EnumItemId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::ContentValue;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::FontValue;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::Args;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::typeof_value;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::lua::types::in_kinds::TWO32;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::cfunction::in_luacore::Kind::Library;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::lock_metatable;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise_at_caller;
    }
    pub mod users {
        pub use r_engine_script::lua::users::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use crate::lua::users::in_services::register;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::Args;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::lua::typeof_value;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::lock_metatable;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise_at_caller;
    }
    pub use r_engine_script::lua::vector_methods;
    pub mod vms {
        pub use r_engine_anim::lua::vms::in_anim;
        pub use r_engine_script::lua::vms::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use crate::lua::vms::in_services::studio_globals;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    }
    pub use crate::lua::cfunction::over_rust as named;
    pub use crate::lua::in_services::library_function;
    pub use crate::lua::in_services::wrapped;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_fn;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_unit;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_val;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::create_boxed_val2;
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
    #[doc(hidden)]
    pub mod in_services;
    #[allow(unused_imports)] pub(crate) use crate::project;
    #[allow(unused_imports)] pub(crate) use crate::services;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::mount::in_engine::DomTemplate;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::mount::in_engine::Mounting;
    #[allow(unused_imports)] pub(crate) use r_engine_project::mount::in_project::Project;
    #[allow(unused_imports)] pub(crate) use r_engine_project::mount::in_project::ProjectSpec;
}
pub mod output {
    pub use r_engine_base::output::*;
    pub use r_engine_engine::output::in_engine;
    pub use r_engine_engine::output::in_engine::Output;
}
pub mod path2d {
    pub use r_engine_gui::path2d::*;
}
pub mod player_scripts;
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
    #[doc(hidden)]
    pub mod in_services;
    #[cfg(feature = "bundles")]
    pub mod model_assets {
        pub use r_engine_project::project::model_assets::*;
        pub mod conversion_digest {
            pub use r_engine_engine::project::model_assets::conversion_digest::*;
        }
        pub use r_engine_anim::project::model_assets::in_anim;
        pub use r_engine_engine::project::model_assets::in_engine;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::dom::flags;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        pub use crate::project::model_assets::in_services::before_child;
        pub use crate::project::model_assets::in_services::before_leaving;
        pub use crate::project::model_assets::in_services::before_parent;
        pub use crate::project::model_assets::in_services::import_tagged;
        pub use crate::project::model_assets::in_services::materialize;
        pub use crate::project::model_assets::in_services::mount;
        pub use crate::project::model_assets::in_services::requested;
        pub use crate::project::model_assets::in_services::reveal;
        #[allow(unused_imports)] pub(crate) use crate::services;
        pub use r_engine_anim::project::model_assets::in_anim::fetching_asset;
        pub use r_engine_anim::project::model_assets::in_anim::load_asset;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
        pub use r_engine_engine::project::model_assets::in_engine::BundleStore;
        pub use r_engine_engine::project::model_assets::in_engine::Decoding;
        pub use r_engine_engine::project::model_assets::in_engine::LoadedPlan;
        pub use r_engine_engine::project::model_assets::in_engine::LoadedPlans;
        pub use r_engine_engine::project::model_assets::in_engine::ModelAssets;
        pub use r_engine_engine::project::model_assets::in_engine::alias_source;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::clear_root;
        pub use r_engine_engine::project::model_assets::in_engine::conversion_digest;
        pub use r_engine_engine::project::model_assets::in_engine::convert_file;
        pub use r_engine_engine::project::model_assets::in_engine::converted_key;
        pub use r_engine_engine::project::model_assets::in_engine::folder;
        pub use r_engine_engine::project::model_assets::in_engine::forget_stale_bundles;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::import_from;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::import_from_plans;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::import_root;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::import_root_plans;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::install;
        pub use r_engine_engine::project::model_assets::in_engine::keep;
        pub use r_engine_engine::project::model_assets::in_engine::keep_bundles;
        pub use r_engine_engine::project::model_assets::in_engine::keep_bundles_in;
        pub use r_engine_engine::project::model_assets::in_engine::kept_plan;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::kept_unless_noted;
        pub use r_engine_engine::project::model_assets::in_engine::loaded_key;
        pub use r_engine_engine::project::model_assets::in_engine::loaded_plan;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::made_here;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::mark_above;
        pub use r_engine_engine::project::model_assets::in_engine::place_all;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::plan_for;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::plans_in_order;
        pub use r_engine_engine::project::model_assets::in_engine::prepare_ahead;
        pub use r_engine_engine::project::model_assets::in_engine::read_plan;
        pub use r_engine_engine::project::model_assets::in_engine::remember;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::root_plans;
        pub use r_engine_engine::project::model_assets::in_engine::share_aliases;
        pub use r_engine_engine::project::model_assets::in_engine::stop;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::project::model_assets::in_engine::tagged_waiting;
        pub use r_engine_engine::project::model_assets::in_engine::tags_for;
        pub use r_engine_engine::project::model_assets::in_engine::take_aliases;
        pub use r_engine_engine::project::model_assets::in_engine::warm;
        #[allow(unused_imports)] pub(crate) use r_engine_project::project::ModelAssetsOverride;
        #[allow(unused_imports)] pub(crate) use r_engine_project::project::project_setting;
        #[allow(unused_imports)] pub(crate) use rustc_hash::FxHashMap;
        #[allow(unused_imports)] pub(crate) use rustc_hash::FxHashSet;
        #[allow(unused_imports)] pub(crate) use std::path::Path;
        #[allow(unused_imports)] pub(crate) use std::path::PathBuf;
    }
    pub mod plan {
        pub use r_engine_engine::project::plan::*;
        pub mod codec {
            pub use r_engine_engine::project::plan::codec::in_engine;
            pub use r_engine_project::project::plan::codec::*;
        }
    }
    pub use crate::project::in_services::Prescan;
    pub use crate::project::in_services::materialize_deep;
    pub use crate::project::in_services::mount_at;
    pub use crate::project::in_services::mount_at_with_node;
    pub use crate::project::in_services::mount_layout_root;
    pub use crate::project::in_services::mount_place_content;
    pub use crate::project::in_services::mount_subtree;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    pub use r_engine_engine::project::in_engine::ProjectState;
    pub use r_engine_engine::project::in_engine::SnapshotPlan;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::apply_meta;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::apply_node_values;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::apply_node_values_as;
    pub use r_engine_engine::project::in_engine::apply_studio_names;
    pub use r_engine_engine::project::in_engine::begin_root_listings;
    pub use r_engine_engine::project::in_engine::bundle_waits;
    pub use r_engine_engine::project::in_engine::convert_model;
    pub use r_engine_engine::project::in_engine::end_root_listings;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::ensure_child;
    pub use r_engine_engine::project::in_engine::find_child;
    pub use r_engine_engine::project::in_engine::find_module_by_path;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::in_project;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::instantiate_model;
    pub use r_engine_engine::project::in_engine::instantiate_snapshot;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::keep_listing;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::last_child;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::lighting_given;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::listed_target;
    pub use r_engine_engine::project::in_engine::load_model;
    pub use r_engine_engine::project::in_engine::load_snapshot;
    pub use r_engine_engine::project::in_engine::materialize;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::mount_beside_service;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::mount_child_nodes;
    pub use r_engine_engine::project::in_engine::mount_children;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::mount_directory;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::mount_directory_as;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::mount_file;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::mount_http;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::mount_plain_directory_as;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::mount_project_node;
    pub use r_engine_engine::project::in_engine::mount_stand_in_packages;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::mounted_plan;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::names_made;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::nested_project;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::note_rojo_id;
    pub use r_engine_engine::project::in_engine::placeholder_used;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::plain_directory_on_service;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::read_meta;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::read_project_file;
    pub use r_engine_engine::project::in_engine::rename;
    pub use r_engine_engine::project::in_engine::repo_path;
    pub use r_engine_engine::project::in_engine::resolve_rojo_refs;
    pub use r_engine_engine::project::in_engine::share_studio;
    pub use r_engine_engine::project::in_engine::snapshot_plan_path;
    pub use r_engine_engine::project::in_engine::snapshot_service;
    pub use r_engine_engine::project::in_engine::studio_share;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::take_node_class;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::take_place_class;
    pub use r_engine_engine::project::in_engine::take_studio;
    pub use r_engine_engine::project::in_engine::use_studio_hierarchy;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::project::in_engine::with_ignored;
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
    
    #[allow(unused_imports)] pub(crate) use crate::dom::flags;
    #[allow(unused_imports)] pub(crate) use crate::instance as core;
    #[allow(unused_imports)] pub(crate) use crate::services;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::KClass;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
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
    #[doc(hidden)]
    pub mod in_services;
    #[allow(unused_imports)] pub(crate) use crate::profile;
    pub use crate::scheduler::in_services::deliver_log;
    pub use crate::scheduler::in_services::flush_deferred;
    pub use crate::scheduler::in_services::flush_deferred_once;
    #[allow(unused_imports)] pub(crate) use crate::scheduler::in_services::handler_label;
    #[allow(unused_imports)] pub(crate) use crate::scheduler::in_services::run_at_once;
    pub use crate::scheduler::in_services::skip_idle;
    #[allow(unused_imports)] pub(crate) use r_engine_anim::scheduler::in_anim::child_answers;
    #[allow(unused_imports)] pub(crate) use r_engine_anim::scheduler::in_anim::job_args;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::DispatchPrice;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::EngineJob;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::Ran;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::Report;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::Rounds;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::end_handler_sample;
    #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::pack_outcome_for;
    #[allow(unused_imports)] pub(crate) use r_engine_base::signal::in_base::SignalId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    pub use r_engine_gui::scheduler::in_gui::frame_idle;
    #[allow(unused_imports)] pub(crate) use r_engine_gui::scheduler::in_gui::release_render_signals;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::scheduler::in_kinds::QueuedJob;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::scheduler::in_kinds::ThreadEnd;
    #[allow(unused_imports)] pub(crate) use r_engine_physics::scheduler::in_physics::resumption_point;
    pub use r_engine_script::scheduler::in_script::use_recorded_clock;
}
pub mod scripts {
    pub use r_engine_engine::scripts::*;
    #[doc(hidden)]
    pub mod in_services;
    pub use crate::scripts::in_services::run_start;
    pub use crate::scripts::in_services::start_now;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::scripts::in_luacore::Pending;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::scripts::in_luacore::Run;
}
pub mod services;
pub mod signal {
    pub use r_engine_engine::signal::*;
}
pub mod sort {
    pub use r_engine_base::sort::*;
    #[allow(unused_imports)] pub(crate) use r_engine_base::sort::order::by;
    #[allow(unused_imports)] pub(crate) use r_engine_base::sort::order::by_key;
}
pub use r_engine_engine::sound_wave;
pub mod styles {
    pub use r_engine_gui::styles::*;
    pub mod cast {
        pub use r_engine_gui::styles::cast::*;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::cast::in_kinds::Styled;
    }
    #[doc(hidden)]
    pub mod in_services;
    pub mod lists {
        pub use r_engine_gui::styles::lists::*;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        #[allow(unused_imports)] pub(crate) use crate::styles::lists::in_services::install;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::in_kinds::Names;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
    }
    pub mod query {
        pub use r_engine_engine::styles::query::*;
        pub use r_engine_gui::styles::query::in_gui;
    }
    pub mod transition {
        pub use r_engine_engine::styles::transition::*;
        pub use r_engine_gui::styles::transition::in_gui;
    }
    #[allow(unused_imports)] pub(crate) use crate::styles::in_services::install;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::Behaviors;
    #[allow(unused_imports)] pub(crate) use r_engine_gui::styles::resolve::pass;
    #[allow(unused_imports)] pub(crate) use r_engine_gui::styles::resolve::pass_pending;
    #[allow(unused_imports)] pub(crate) use r_engine_gui::styles::resolve::pass_ready;
    #[allow(unused_imports)] pub(crate) use r_engine_gui::styles::resolve::state_pass;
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
        pub use r_engine_world::world::camera::*;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        pub use crate::world::camera::in_services::install;
        #[allow(unused_imports)] pub(crate) use r_engine_anim::world::camera::in_anim::install_methods;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::in_engine::cframe_name;
        pub(crate) use r_engine_physics::world::camera::in_physics::float_argument;
        #[allow(unused_imports)] pub(crate) use r_engine_script::world::camera::in_script::cast_name;
    }
    pub mod camera_moves {
        pub use r_engine_anim::world::camera_moves::in_anim;
        #[allow(unused_imports)] pub(crate) use r_engine_anim::world::camera_moves::in_anim::install_aliases;
        pub use r_engine_world::world::camera_moves::*;
    }
    pub mod character_mood;
    pub mod character_sounds {
        pub use r_engine_sound::world::character_sounds::*;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        #[allow(unused_imports)] pub(crate) use crate::world::character_sounds::in_services::network_step;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::scheduler::in_base::Muted;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::character_sounds::in_engine::Names;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::character_sounds::in_kinds::Bound;
    }
    pub mod convex {
        pub use r_engine_kinds::world::convex::in_kinds;
        pub use r_engine_kinds::world::convex::in_kinds::sweep_sphere_triangle;
        pub use r_engine_solver::world::convex::*;
    }
    pub mod csg {
        pub use r_engine_sound::world::csg::*;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::world::csg::in_services::install;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::meshes::in_kinds::UvTriangles;
    }
    pub mod default_listener;
    pub mod gravity {
        pub use r_engine_anim::world::gravity::in_anim;
        pub use r_engine_engine::world::gravity::in_engine;
        pub use r_engine_kinds::world::gravity::compound;
        pub use r_engine_kinds::world::gravity::in_kinds;
        pub use r_engine_physics::world::gravity::in_physics;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::world::frame;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_services::cloned;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_services::pivot_read;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_services::placed_member;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_services::placed_read;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_services::placed_read_charged;
        #[allow(unused_imports)] pub(crate) use crate::world::joints;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::gravity::in_engine::set_body;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::STALE_STEP;
        #[allow(unused_imports)] pub(crate) use r_engine_physics::world::gravity::in_physics::hold_path;
        pub use r_engine_solver::world::gravity::in_solver;
        pub use r_engine_world::world::gravity::in_world;
        #[allow(unused_imports)] pub(crate) use r_engine_world::world::gravity::in_world::STALE_MOTION;
    }
    pub mod humanoid {
        pub use r_engine_engine::world::humanoid::in_engine;
        pub use r_engine_kinds::world::humanoid::in_kinds;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::world::humanoid::in_services::state_now;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::humanoid::in_engine::Names;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::humanoid::in_engine::SWIMMING;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::humanoid::in_kinds::JUMPING;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::humanoid::in_kinds::RUNNING;
    }
    pub use r_engine_anim::world::in_anim;
    pub mod interact {
        pub use r_engine_sound::world::interact::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use crate::world::interact::in_services::key;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::EnumItemId;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    }
    pub mod joints {
        pub use r_engine_physics::world::joints::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use r_engine_world::world::joints::in_world;
        pub mod listed {
            pub use r_engine_engine::world::joints::listed::*;
            pub use r_engine_physics::world::joints::listed::in_physics;
        }
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_services::join_moved;
        pub use crate::world::joints::in_services::join_to_outsiders;
        pub use crate::world::joints::in_services::make_joints;
        pub use crate::world::joints::in_services::make_model_joints;
        pub use crate::world::joints::in_services::unjoin_from_outsiders;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_services::unjoin_to_move;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::Setup;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::alive;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::ensure_scanned;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::grid_root;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::is_anchored;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::is_part;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::joint_home;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::link_count;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::parts_of;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::joints::in_engine::world_of;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Kind;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::step;
        #[allow(unused_imports)] pub(crate) use r_engine_world::world::joints::in_world::Surfaces;
        pub use r_engine_world::world::joints::in_world::install;
        #[allow(unused_imports)] pub(crate) use r_engine_world::world::joints::in_world::joins_again;
        pub use r_engine_world::world::joints::in_world::move_alone;
        pub use r_engine_world::world::joints::in_world::property_changed;
        pub use r_engine_world::world::joints::in_world::reparented;
        #[allow(unused_imports)] pub(crate) use r_engine_world::world::joints::in_world::take_up_at;
    }
    pub mod model_bounds {
        pub use r_engine_world::world::model_bounds::*;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::world::model_bounds::in_services::install;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
    }
    pub mod mouse {
        pub use r_engine_anim::world::mouse::in_anim;
        pub use r_engine_anim::world::mouse::in_anim::install;
        pub use r_engine_world::world::mouse::*;
    }
    pub mod navigation {
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::navigation::in_kinds::Action;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::navigation::in_kinds::Agent;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::navigation::in_kinds::Waypoint;
        pub use r_engine_sound::world::navigation::*;
    }
    pub mod ownership {
        pub use r_engine_engine::world::ownership::in_engine;
        pub use r_engine_kinds::world::ownership::in_kinds;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::world::joints;
        #[allow(unused_imports)] pub(crate) use crate::world::ownership::in_services::buffer_write;
        #[allow(unused_imports)] pub(crate) use crate::world::ownership::in_services::keeps_own_motion;
        #[allow(unused_imports)] pub(crate) use crate::world::ownership::in_services::remote;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
    }
    pub mod part_sensor {
        pub use r_engine_anim::world::part_sensor::in_anim;
        pub use r_engine_world::world::part_sensor::*;
    }
    pub mod parts {
        pub use r_engine_anim::world::parts::in_anim;
        pub use r_engine_world::world::parts::*;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::world::joints;
        #[allow(unused_imports)] pub(crate) use crate::world::parts::in_services::break_joints;
        #[allow(unused_imports)] pub(crate) use crate::world::parts::in_services::break_model_joints;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use std::rc::Rc;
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
            #[doc(hidden)]
            pub mod in_services;
            pub mod reports {
                pub use r_engine_engine::world::physics::events::reports::in_engine;
                pub use r_engine_kinds::world::physics::events::reports::in_kinds;
            }
            #[allow(unused_imports)] pub(crate) use crate::world::joints;
            #[allow(unused_imports)] pub(crate) use crate::world::physics::events::in_services::withdraw_tree;
            #[allow(unused_imports)] pub(crate) use crate::world::physics::events::in_services::workspace_crossing;
            #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
            #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
            #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
        }
        pub mod humanoid {
            pub mod activity {
                pub use r_engine_engine::world::physics::humanoid::activity::*;
            }
            #[doc(hidden)]
            pub mod climb;
            #[doc(hidden)]
            pub mod floor;
            pub use r_engine_engine::world::physics::humanoid::in_engine;
            pub use r_engine_kinds::world::physics::humanoid::in_kinds;
            #[doc(hidden)]
            pub mod in_services;
            pub mod motion {
                pub use r_engine_kinds::world::physics::humanoid::motion::*;
                #[doc(hidden)]
                pub mod in_services;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::motion::in_services::REST_SPEED;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::motion::in_services::SUPPORT_SLOP;
            }
            pub mod scale {
                pub use r_engine_kinds::world::physics::humanoid::scale::in_kinds;
                #[doc(hidden)]
                pub mod in_services;
                #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
                #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
                #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
            }
            pub mod seat {
                pub use r_engine_kinds::world::physics::humanoid::seat::in_kinds;
            }
            pub mod steady {
                pub use r_engine_kinds::world::physics::humanoid::steady::*;
                #[doc(hidden)]
                pub mod in_services;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::steady::in_services::end_position;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::Bodies;
            }
            pub mod translation {
                pub use r_engine_engine::world::physics::humanoid::translation::*;
                #[doc(hidden)]
                pub mod in_services;
                pub use crate::world::physics::humanoid::translation::in_services::GroupsInServices;
                #[allow(unused_imports)] pub(crate) use r_engine_engine::world::physics::humanoid::in_engine::Rig;
                #[allow(unused_imports)] pub(crate) use r_engine_engine::world::physics::rows::in_engine::Step;
            }
            pub mod walk {
                pub mod flight {
                    pub use r_engine_engine::world::physics::humanoid::walk::flight::*;
                }
                pub use r_engine_engine::world::physics::humanoid::walk::in_engine;
                pub use r_engine_kinds::world::physics::humanoid::walk::in_kinds;
                #[doc(hidden)]
                pub mod in_services;
                pub mod mixed {
                    pub use r_engine_engine::world::physics::humanoid::walk::mixed::in_engine;
                    #[allow(unused_imports)] pub(crate) use r_engine_engine::world::physics::humanoid::walk::mixed::in_engine::Mixed;
                    pub use r_engine_kinds::world::physics::humanoid::walk::mixed::in_kinds;
                }
                pub mod slice {
                    pub use r_engine_engine::world::physics::humanoid::walk::slice::*;
                    #[doc(hidden)]
                    pub mod in_services;
                    #[allow(unused_imports)] pub(crate) use r_engine_engine::world::physics::humanoid::in_engine::Rig;
                    #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::physics::humanoid::walk::slice::in_kinds::Lane;
                    #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::physics::in_kinds::Frame;
                    #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::Bodies;
                    #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::broad::in_solver::Bounds;
                    #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::collide::Pose;
                }
                #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::floor;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::motion::in_services::REST_SPEED;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::walk::in_services::eligible_body;
                #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::walk::in_services::sensor_radius;
                #[allow(unused_imports)] pub(crate) use r_engine_engine::world::physics::humanoid::in_engine::Rig;
                #[allow(unused_imports)] pub(crate) use r_engine_engine::world::physics::humanoid::walk::in_engine::Runner;
                #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::humanoid::in_kinds::RUNNING;
                #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::physics::humanoid::walk::in_kinds::tiles;
                pub use r_engine_kinds::world::physics::humanoid::walk::tick;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::Bodies;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::BodyId;
                #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::collide::Pose;
            }
            #[allow(unused_imports)] pub(crate) use crate::world::humanoid::in_services::DEAD;
            #[allow(unused_imports)] pub(crate) use crate::world::humanoid::in_services::FREEFALL;
            #[allow(unused_imports)] pub(crate) use crate::world::humanoid::in_services::LANDED;
            #[allow(unused_imports)] pub(crate) use crate::world::physics::humanoid::floor::Footprint;
            #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
            #[allow(unused_imports)] pub(crate) use r_engine_engine::world::humanoid::in_engine::SWIMMING;
            #[allow(unused_imports)] pub(crate) use r_engine_engine::world::physics::humanoid::in_engine::Rig;
            #[allow(unused_imports)] pub(crate) use r_engine_engine::world::physics::rows::in_engine::Step;
            #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::humanoid::in_kinds::CLIMBING;
            #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::humanoid::in_kinds::JUMPING;
            #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::humanoid::in_kinds::RUNNING;
            #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::physics::humanoid::in_kinds::Drive;
            #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::physics::humanoid::in_kinds::Feedback;
            #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::physics::humanoid::in_kinds::WalkInput;
            #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::body::BodyId;
            #[allow(unused_imports)] pub(crate) use r_engine_solver::world::physics::collide::Pose;
        }
        pub use r_engine_physics::world::physics::in_physics;
        #[doc(hidden)]
        pub mod in_services;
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
        #[allow(unused_imports)] pub(crate) use crate::world::joints;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
    }
    pub mod query {
        pub use r_engine_physics::world::query::*;
    }
    pub use r_engine_sound::world::region;
    pub mod sound {
        pub use r_engine_sound::world::sound::playback as in_anim;
        pub use r_engine_sound::world::sound::*;
        #[doc(hidden)]
        pub mod in_services;
        #[allow(unused_imports)] pub(crate) use crate::world::sound::in_services::loudness;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::sound::playback::asset_file;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::sound::playback::length_of;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use r_engine_engine::world::sound::in_engine::copy_read;
    }
    pub mod terrain {
        pub use r_engine_kinds::world::terrain::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use crate::world::terrain::in_services::install;
        #[allow(unused_imports)] pub(crate) use glam::IVec3;
        #[allow(unused_imports)] pub(crate) use glam::Vec3;
        pub use r_engine_physics::world::terrain::in_physics;
        pub use r_engine_physics::world::terrain::in_physics::MATERIALS;
        pub use r_engine_sound::world::terrain::in_sound;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::CHANNELS;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::Channel;
        pub use r_engine_sound::world::terrain::in_sound::GRASS;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::MOST_FILLED;
        pub use r_engine_sound::world::terrain::in_sound::MOST_READ;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::Materials;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::SLOTS;
        pub use r_engine_sound::world::terrain::in_sound::VoxelsInSound;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::aligned_region;
        pub use r_engine_sound::world::terrain::in_sound::channel_occupancy;
        pub use r_engine_sound::world::terrain::in_sound::channel_steps;
        pub use r_engine_sound::world::terrain::in_sound::checked_region;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::chunk_guard;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::copy_region;
        pub use r_engine_sound::world::terrain::in_sound::crater;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::edit;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::extents;
        pub use r_engine_sound::world::terrain::in_sound::fill_guard;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::paste_region;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::read_voxels;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::region_cells;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::region_of;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::room_guard;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::split_cell;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::typed;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::variant_exists;
        pub use r_engine_sound::world::terrain::in_sound::version;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::writable_slot;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::write_voxel_channels;
        #[allow(unused_imports)] pub(crate) use r_engine_sound::world::terrain::in_sound::write_voxels;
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
    #[allow(unused_imports)] pub(crate) use r_engine_engine::services::in_engine::MethodFn;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::world::in_engine::model_pivot;
    #[allow(unused_imports)] pub(crate) use r_engine_engine::world::in_engine::world_root_of;
}
#[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::Extension;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::LogLine;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::Options;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::RunContext;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::ScriptError;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::Watch;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::is_standalone;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::state_dir;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
#[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Engine;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::Hooks;
#[allow(unused_imports)] pub(crate) use r_engine_engine::in_engine::State;
