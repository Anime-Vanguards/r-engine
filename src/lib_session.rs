//! The frame loop, replication and recording session driver.

pub use r_engine_vm::alloc;
pub mod animation {
    pub(crate) use r_engine_anim::animation::source::enable_cold;
    pub use r_engine_anim::animation::*;
    pub use crate::behaviors::animation::in_services;
    pub use r_engine_anim::animation::source;
    pub use crate::behaviors::animation::in_services::arrivals;
    pub(crate) use crate::behaviors::animation::in_services::receive;
}
pub use r_engine_vm::boundary;
pub use r_engine_engine::census;
pub use r_engine_engine::client_profile;
pub use r_engine_vm::cost;
pub use r_engine_engine::derived;
pub use r_engine_engine::dom;
pub mod emulator {
    pub use r_engine_engine::emulator::*;
    pub use crate::startup::emulator::in_motion;
    #[doc(hidden)]
    pub mod in_sync;
    pub(crate) use crate::session::scheduler;
    pub use crate::startup::emulator::in_motion::EmulatorInMotion;
    pub use crate::behaviors::emulator::in_services::EmulatorInServices;
}
pub use r_engine_vm::env_track;
pub use r_engine_engine::files;
pub use r_engine_engine::hostcall;
pub mod instance {
    pub use r_engine_engine::instance::*;
    pub use r_engine_engine::dispatch::instance::in_services::add_tag;
    pub use r_engine_engine::dispatch::instance::in_services::remove_tag;
    pub use r_engine_engine::dispatch::instance::in_services::set_attribute;
    pub use r_engine_engine::dispatch::instance::in_services::set_parent;
    pub(crate) use r_engine_engine::dispatch::instance::in_services::set_parent_unlocked;
    pub use r_engine_engine::scene::instance::in_world::raw_set;
}
pub use crate::startup::launch;
pub mod loopback;
pub mod lua {
    pub use r_engine_engine::lua::*;
    pub use r_engine_engine::lua::convert;
    pub mod globals {
        pub(crate) use r_engine_engine::dispatch::lua::globals::in_services::call_with_outcome;
        pub use crate::rigs::lua::globals::*;
        #[doc(hidden)]
        pub mod in_sync;
        pub(crate) use crate::session::scheduler;
        pub(crate) use r_engine_engine::in_engine::Engine;
    }
    pub mod instance {
        pub use r_engine_lualib::lua::instance::*;
        pub(crate) use r_engine_engine::dispatch::lua::instance::in_services::method_function;
    }
    pub mod modules {
        pub use r_engine_engine::runtime::lua::modules::*;
        pub use crate::startup::lua::modules::in_motion::warm_engine_luau;
        pub mod store {
            pub use r_engine_engine::runtime::lua::modules::store::in_script::set_suppress_per_run_flush;
        }
        pub use r_engine_engine::dispatch::lua::modules::in_services::environment_with;
    }
    pub use r_engine_engine::lua::raw;
    pub use r_engine_engine::runtime::lua::secret;
    pub mod stand_ins {
        pub(crate) use r_engine_engine::members::lua::stand_ins::in_anim::answer;
    }
    pub use crate::startup::lua::stubs;
    pub use r_engine_engine::runtime::lua::types;
    pub use r_engine_engine::runtime::lua::vms;
}
pub mod luau_profile {
    pub use r_engine_vm::luau_profile::*;
    pub use r_engine_engine::luau_profile::in_engine::engine_step;
    pub use r_engine_engine::luau_profile::in_engine::install;
    pub use r_engine_engine::luau_profile::in_engine::install_server;
    pub use r_engine_engine::luau_profile::in_engine::mark_frames;
    pub use r_engine_engine::luau_profile::in_engine::set_phase;
}
pub use r_engine_engine::lune_json;
pub mod meshes_collision {
    pub use r_engine_engine::meshes_collision::in_engine::receive;
    pub use r_engine_engine::spatial::meshes_collision::in_physics::binding;
}
pub use r_engine_vm::microprofile;
pub use crate::startup::mount;
pub use r_engine_vm::output;
pub use crate::behaviors::player_scripts;
pub use r_engine_vm::profile;
pub use r_engine_vm::packed;
pub use r_engine_engine::profiler;
pub mod project {
    pub use r_engine_engine::dispatch::project::in_services::mount_later;
    pub(crate) use r_engine_engine::dispatch::project::in_services::give_migrated_lighting;
    pub use r_engine_services::project::*;
}
pub mod record {
    #[doc(hidden)]
    pub mod batch_profile;
    #[cfg(feature = "cli")]
    pub mod batch_stream;
    pub mod run;
}
pub use r_engine_vm::reflection;
pub mod scheduler {
    pub use r_engine_engine::scheduler::*;
    #[doc(hidden)]
    pub mod in_sync;
    pub(crate) use crate::session::profile;
    pub use crate::session::scheduler::in_sync::run_until;
    pub use crate::session::scheduler::in_sync::step;
    pub use crate::session::scheduler::in_sync::step_one;
    pub(crate) use r_engine_vm::scheduler::in_base::BeatClock;
    pub(crate) use r_engine_engine::in_engine::Engine;
    pub use r_engine_engine::dispatch::scheduler::in_services::deliver_log;
    pub use r_engine_engine::dispatch::scheduler::in_services::flush_deferred;
    pub(crate) use r_engine_engine::dispatch::scheduler::in_services::render;
    pub(crate) use r_engine_engine::dispatch::scheduler::in_services::run_hooks;
    pub(crate) use r_engine_engine::dispatch::scheduler::in_services::run_timers;
    pub use r_engine_engine::dispatch::scheduler::in_services::skip_idle;
}
pub mod scripts {
    pub use r_engine_engine::scripts::*;
    pub use r_engine_engine::dispatch::scripts::in_services::start_now;
}
pub mod services {
    pub use crate::behaviors::services::*;
    pub use r_engine_engine::audio::services::audio;
    pub use crate::input::services::context_actions;
    pub use r_engine_guiserv::services::input_actions;
    pub use r_engine_physics::services::physics;
    pub mod players {
        pub use r_engine_engine::dispatch::services::players::*;
        #[doc(hidden)]
        pub mod in_sync;
        pub(crate) use crate::session::services::players::in_sync::network_step;
        pub(crate) use r_engine_vm::scheduler::in_base::Muted;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::services::players::in_engine::in_players;
        pub(crate) use r_engine_kinds::services::players::in_kinds::Kick;
        pub use crate::rigs::services::players::in_lualib::join;
    }
    pub mod tools {
        pub(crate) use crate::input::services::tools::in_guiserv::client_joined;
        pub(crate) use crate::input::services::tools::in_guiserv::from_client;
        pub(crate) use crate::input::services::tools::in_guiserv::received;
        pub(crate) use crate::input::services::tools::in_guiserv::set_loopback_client;
    }
}
pub use r_engine_vm::sort;
use r_engine_engine::gui_state::styles;
use r_engine_vm::testing;
pub use r_engine_vm::timing;
pub use r_engine_engine::trace;
pub use r_engine_vm::value;
pub use r_engine_vm::vm_assert;
pub mod watchdog {
    pub use r_engine_vm::watchdog::*;
    pub use r_engine_engine::watchdog::in_engine::ScriptTimeout;
}
pub mod world {
    pub use r_engine_world::world::*;
    pub use crate::behaviors::world::character_mood;
    pub mod character_sounds {
        pub(crate) use r_engine_engine::dispatch::world::character_sounds::in_services::network_step;
    }
    pub use crate::behaviors::world::default_listener;
    pub mod interact {
        pub use crate::behaviors::world::interact::in_services::key;
        pub use r_engine_world::geometry::world::interact::*;
    }
    pub mod joints {
        pub use r_engine_engine::spatial::world::joints::*;
        pub mod unread {
            pub(crate) use r_engine_engine::world::joints::unread::in_engine::Loose;
            pub use r_engine_engine::spatial::world::joints::unread::*;
        }
        pub(crate) use r_engine_engine::world::joints::in_engine::grid_root;
    }
    pub use r_engine_motion::world::ownership;
    pub mod physics {
        #[cfg(feature = "cli")]
        pub use r_engine_engine::world::physics::{enter_job, set_job_tokens};
        pub(crate) use r_engine_motion::world::physics::in_motion::warn_linked_place_solver;
    }
    pub mod sound {
        pub(crate) use r_engine_engine::playback::world::sound::playback::step;
        pub use r_engine_engine::playback::world::sound::*;
    }
    pub use r_engine_kinds::world::terrain;
}
pub(crate) use r_engine_vm::dom::in_base::InstanceId;
pub(crate) use r_engine_kinds::in_base::Options;
pub(crate) use r_engine_vm::in_base::RunContext;
pub(crate) use r_engine_vm::in_base::{default_output_path, is_standalone_binary, require_standalone_state, state_dir};
pub(crate) use r_engine_vm::reflection::ClassId;
pub(crate) use r_engine_vm::reflection::K;
pub(crate) use r_engine_vm::reflection::NameId;
pub(crate) use r_engine_vm::reflection::Reflection;
pub(crate) use r_engine_vm::value::Value;
pub(crate) use r_engine_engine::emulator::Emulator;
pub(crate) use r_engine_engine::in_engine::Engine;
pub(crate) use r_engine_engine::in_engine::Hooks;
pub(crate) use r_engine_engine::in_engine::State;
