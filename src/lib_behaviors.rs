//! Behaviors that connect two or more subsystems at installation time.

pub use r_engine_vm::alloc;
pub mod animation {
    pub use r_engine_anim::animation::*;
    pub mod curves {
        pub use r_engine_anim::animation::curves::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::behaviors::animation::curve;
        pub use crate::behaviors::animation::curves::in_services::install;
        pub(crate) use crate::behaviors::instance as core;
        pub(crate) use r_engine_engine::members::animation::keys::MarkerKey;
        pub(crate) use r_engine_engine::members::lua::curve_keys::in_anim::LRotationCurveKey;
        pub(crate) use r_engine_engine::members::services::in_anim::method;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::value::Str;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::services::in_engine::Behaviors;
        pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise;
        pub(crate) use r_engine_luacore::lua::in_luacore::values;
    }
    #[doc(hidden)]
    pub mod in_services;
    pub mod members {
        pub use r_engine_anim::animation::members::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::behaviors::animation::members::in_services::install;
        pub(crate) use r_engine_engine::members::services::in_anim::method;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::services::in_engine::Behaviors;
        pub(crate) use r_engine_luacore::lua::in_luacore::none;
    }
    pub mod source {
        pub use r_engine_anim::animation::source::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::behaviors::animation::clip;
        pub(crate) use crate::behaviors::content_id;
        pub(crate) use r_engine_anim::animation::clip::Tree;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::project::plan::ModelPlan;
    }
    pub(crate) use crate::behaviors::animation::in_services::fetched;
    pub(crate) use crate::behaviors::animation::in_services::load_engine_track;
    pub(crate) use crate::behaviors::instance as core;
    pub(crate) use r_engine_anim::animation::clip::priority_rank;
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    pub(crate) use r_engine_vm::in_base::ScriptError;
    pub(crate) use r_engine_vm::reflection::NameId;
    pub(crate) use r_engine_vm::value::Str;
    pub(crate) use r_engine_vm::value::Value;
    pub(crate) use r_engine_engine::in_engine::Engine;
    pub(crate) use r_engine_engine::lua::Args;
    pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
}
pub use r_engine_vm::boundary;
pub use r_engine_vm::content_id;
pub mod cost {
    pub use r_engine_engine::members::cost::read_property_extra;
    pub use r_engine_vm::cost::*;
    #[doc(hidden)]
    pub use r_engine_engine::dispatch::cost::in_services;
    pub use in_services::*;
}
pub use r_engine_engine::dom;
pub mod emulator {
    pub use r_engine_engine::emulator::*;
    #[doc(hidden)]
    pub mod in_services;
    pub(crate) use r_engine_engine::lua::globals::in_engine::Call;
}
pub mod fetches {
    pub use r_engine_engine::fetches::*;
    #[doc(hidden)]
    pub mod in_services;
    pub(crate) use r_engine_engine::in_engine::Engine;
}
pub use r_engine_project::files;
pub(crate) use r_engine_assets::images;
pub mod gui {
    pub use r_engine_gui::gui::*;
    pub mod hit {
        pub use r_engine_gui::gui::hit::*;
        pub(crate) use r_engine_gui::gui::hit::world::Distances;
    }
    #[doc(hidden)]
    pub mod in_services;
    pub mod layout {
        pub use r_engine_engine::gui::layout::*;
        pub mod install {
            pub use r_engine_gui::gui::layout::install::*;
            #[doc(hidden)]
            pub mod in_services;
            pub(crate) use crate::behaviors::gui::layout::install::in_services::lazy_parent;
            pub(crate) use r_engine_vm::dom::in_base::InstanceId;
            pub(crate) use r_engine_vm::reflection::NameId;
            pub(crate) use r_engine_vm::value::Value;
            pub(crate) use r_engine_engine::in_engine::Engine;
            pub(crate) use r_engine_engine::services::in_engine::GetterFn;
        }
        pub mod pages {
            pub use r_engine_gui::gui::layout::pages::*;
            #[doc(hidden)]
            pub mod in_services;
            pub(crate) use crate::behaviors::gui::layout::pages::in_services::install;
            pub(crate) use r_engine_engine::in_engine::Engine;
            pub(crate) use r_engine_gui::gui::layout::install::pages;
        }
        pub use crate::behaviors::gui::layout::install::in_services::install;
        pub use crate::behaviors::gui::layout::install::in_services::install_server;
        pub(crate) use r_engine_kinds::gui::layout::ids::Ids;
    }
    pub use r_engine_engine::gui::styled;
    pub(crate) use r_engine_engine::in_engine::Engine;
}
pub use r_engine_engine::in_engine;
pub mod instance {
    pub use r_engine_engine::instance::*;
    #[doc(hidden)]
    pub use r_engine_engine::dispatch::instance::in_services;
    pub use crate::behaviors::instance::in_services::new_instance;
    pub use crate::behaviors::instance::in_services::set_parent;
    pub use r_engine_engine::scene::instance::in_world::raw_set;
}
pub mod lua {
    pub use r_engine_engine::lua::*;
    pub mod bindable {
        pub use r_engine_engine::runtime::lua::bindable::*;

        pub(crate) use r_engine_engine::runtime::lua::bindable::in_script::key_name;
    }
    pub mod convert {
        pub use r_engine_engine::runtime::lua::convert::in_script::to_lua;
        pub use r_engine_engine::lua::convert::*;
        pub(crate) use r_engine_luacore::lua::convert::in_luacore::leading_number;
    }
    pub use r_engine_engine::dispatch::lua::curve_keys;
    pub mod globals {
        #[doc(hidden)]
        pub use r_engine_engine::dispatch::lua::globals::in_services;
    }
    pub mod instance {
        #[doc(hidden)]
        pub use r_engine_engine::dispatch::lua::instance::in_services;
        pub use r_engine_engine::playback::lua::instance::in_sound;
        pub(crate) use crate::behaviors::lua::instance::in_services::clone;
        pub(crate) use crate::behaviors::lua::instance::in_services::destroy;
        pub(crate) use crate::behaviors::lua::instance::in_services::find_first_child;
        pub(crate) use crate::behaviors::lua::instance::in_services::materialize;
        pub(crate) use crate::behaviors::lua::instance::in_services::object_arg;
        pub(crate) use crate::behaviors::lua::instance::in_services::set_parent;
        pub(crate) use r_engine_engine::playback::lua::instance::in_sound::set_property;
    }
    pub mod modules {
        #[doc(hidden)]
        pub use r_engine_engine::dispatch::lua::modules::in_services;
        pub use crate::behaviors::lua::modules::in_services::environment;
    }
    pub use r_engine_engine::lua::raw;
}
pub use r_engine_engine::members::meshes;
pub mod player_scripts;
pub mod project {
    pub use r_engine_project::project::*;
    #[doc(hidden)]
    pub use r_engine_engine::dispatch::project::in_services;
    pub use crate::behaviors::project::in_services::materialize_deep;
}
pub use r_engine_vm::reflection;
pub mod scheduler {
    pub use r_engine_engine::scheduler::*;
    #[doc(hidden)]
    pub use r_engine_engine::dispatch::scheduler::in_services;
    pub(crate) use crate::behaviors::scheduler::in_services::run_at_once;
}
pub mod scripts {
    pub use r_engine_engine::scripts::*;
    #[doc(hidden)]
    pub use r_engine_engine::dispatch::scripts::in_services;
    pub use crate::behaviors::scripts::in_services::start_now;
}
pub mod services {
    use r_engine_engine::lua::values;
    pub use r_engine_services::services::*;
    #[doc(hidden)]
    pub use r_engine_engine::dispatch::services::accessories;
    #[doc(hidden)]
    pub use r_engine_engine::scene::services::body_colors;
    pub use r_engine_engine::dispatch::services::clock;
    pub use r_engine_services::services::encoding;
    #[doc(hidden)]
    pub use r_engine_services::services::lighting_changed;
    pub use r_engine_services::services::json;
    #[doc(hidden)]
    pub mod content_provider;
    #[doc(hidden)]
    pub use r_engine_services::services::documented;
    #[doc(hidden)]
    pub use r_engine_engine::dispatch::services::spawn_teams;
    pub mod pathfinding;
    #[doc(hidden)]
    pub use r_engine_engine::dispatch::services::players;
    pub use r_engine_engine::dispatch::services::query;
    #[doc(hidden)]
    pub use r_engine_engine::dispatch::services::collections;
    #[doc(hidden)]
    pub use r_engine_engine::dispatch::services::reflection_data;
    pub use r_engine_services::services::reflection_service;
    #[doc(hidden)]
    pub use r_engine_services::services::script_editor;
    pub use r_engine_engine::dispatch::services::settings;
    pub use r_engine_engine::dispatch::services::starting;
    pub use r_engine_engine::dispatch::services::studio_view;
    pub use r_engine_engine::dispatch::services::teams;
    #[doc(hidden)]
    pub use r_engine_engine::dispatch::services::tools;
    #[doc(hidden)]
    pub use r_engine_services::services::text_filter;
    pub mod tween {
        #[doc(hidden)]
        pub use r_engine_engine::members::services::tween::in_anim;
        pub(crate) use r_engine_engine::members::services::tween::in_anim::cast_name;
    }
    pub use r_engine_services::services::video_frame;
}
pub use r_engine_engine::signal;
pub use r_engine_vm::sort;
pub mod styles {
    pub use r_engine_engine::gui_state::styles::*;
    pub mod cast {
        pub(crate) use r_engine_kinds::styles::cast::in_kinds::Styled;
    }
    #[doc(hidden)]
    pub mod in_services;
    pub mod lists {
        pub use r_engine_engine::gui_state::styles::lists::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::behaviors::instance as core;
        pub(crate) use crate::behaviors::styles::lists::in_services::install;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::ClassId;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_kinds::styles::in_kinds::Names;
        pub(crate) use r_engine_luacore::lua::in_luacore::raise;
    }
    pub(crate) use r_engine_vm::reflection::NameId;
    pub(crate) use r_engine_engine::services::in_engine::Behaviors;
}
pub use r_engine_vm::testing;
pub use r_engine_vm::value;
pub mod world {
    pub use r_engine_world::world::*;
    pub use r_engine_engine::spatial::world::broadphase;
    pub mod camera {
        pub use r_engine_engine::scene::world::camera::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use crate::behaviors::instance as core;
        pub(crate) use r_engine_world::views::world::camera::in_anim::install_methods;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::K;
        pub(crate) use r_engine_vm::reflection::NameId;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::world::in_engine::cframe_name;
        pub(crate) use r_engine_engine::spatial::world::camera::in_physics::float_argument;
        pub(crate) use r_engine_engine::runtime::world::camera::in_script::cast_name;
    }
    pub mod camera_moves {
        pub(crate) use r_engine_world::views::world::camera_moves::in_anim::install_aliases;
        pub use r_engine_world::world::camera_moves::*;
    }
    pub mod character_mood;
    pub mod csg {
        pub use r_engine_world::geometry::world::csg::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        pub(crate) use r_engine_kinds::meshes::in_kinds::UvTriangles;
    }
    pub mod default_listener;
    pub mod gravity {
        #[doc(hidden)]
        pub use r_engine_engine::dispatch::world::gravity::in_services;
        pub(crate) use crate::behaviors::world::gravity::in_services::pivot_read;
    }
    pub mod interact {
        pub use r_engine_world::geometry::world::interact::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::EnumItemId;
        pub(crate) use r_engine_engine::in_engine::Engine;
    }
    pub mod joints {
        pub use r_engine_engine::spatial::world::joints::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use r_engine_engine::scene::world::joints::in_world;
        pub(crate) use crate::behaviors::instance as core;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_vm::reflection::ClassId;
        pub(crate) use r_engine_vm::value::Value;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::in_engine::State;
        pub(crate) use r_engine_engine::world::joints::in_engine::Setup;
        pub(crate) use r_engine_engine::world::joints::in_engine::alive;
        pub(crate) use r_engine_engine::world::joints::in_engine::ensure_scanned;
        pub(crate) use r_engine_engine::world::joints::in_engine::is_part;
        pub(crate) use r_engine_engine::world::joints::in_engine::joint_home;
        pub(crate) use r_engine_engine::world::joints::in_engine::parts_of;
        pub(crate) use r_engine_engine::world::joints::in_engine::world_of;
        pub(crate) use r_engine_kinds::world::joints::in_kinds::Kind;
        pub(crate) use r_engine_kinds::world::joints::in_kinds::step;
        pub(crate) use r_engine_engine::scene::world::joints::in_world::Surfaces;
        pub(crate) use r_engine_engine::scene::world::joints::in_world::joins_again;
        pub(crate) use r_engine_engine::scene::world::joints::in_world::take_up_at;
    }
    pub mod model_bounds {
        pub use r_engine_engine::scene::world::model_bounds::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        pub(crate) use r_engine_engine::in_engine::Engine;
    }
    pub mod navigation {
        pub(crate) use r_engine_kinds::world::navigation::in_kinds::Action;
        pub(crate) use r_engine_kinds::world::navigation::in_kinds::Agent;
        pub(crate) use r_engine_kinds::world::navigation::in_kinds::Waypoint;
        pub use r_engine_world::geometry::world::navigation::*;
    }
    pub use r_engine_engine::spatial::world::query;
    pub mod sound {
        pub use r_engine_engine::playback::world::sound::*;
        #[doc(hidden)]
        pub use r_engine_sound::world::sound::in_services;
        pub(crate) use r_engine_engine::playback::world::sound::playback::length_of;
    }
    pub mod terrain {
        pub use r_engine_kinds::world::terrain::*;
        #[doc(hidden)]
        pub mod in_services;
        pub use r_engine_engine::spatial::world::terrain::in_physics::MATERIALS;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::CHANNELS;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::Channel;
        pub use r_engine_engine::playback::world::terrain::in_sound::GRASS;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::MOST_FILLED;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::Materials;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::SLOTS;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::aligned_region;
        pub use r_engine_engine::playback::world::terrain::in_sound::channel_occupancy;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::chunk_guard;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::copy_region;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::edit;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::extents;
        pub use r_engine_engine::playback::world::terrain::in_sound::fill_guard;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::paste_region;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::read_voxels;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::region_cells;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::region_of;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::room_guard;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::split_cell;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::typed;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::variant_exists;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::writable_slot;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::write_voxel_channels;
        pub(crate) use r_engine_engine::playback::world::terrain::in_sound::write_voxels;
    }
    pub use r_engine_world::world::terrain_colors;
    pub(crate) use r_engine_engine::services::in_engine::MethodFn;
}
pub(crate) use r_engine_vm::dom::in_base::InstanceId;
pub(crate) use r_engine_vm::in_base::Extension;
pub(crate) use r_engine_vm::in_base::RunContext;
pub(crate) use r_engine_vm::in_base::state_dir;
pub(crate) use r_engine_vm::reflection::ClassId;
pub(crate) use r_engine_vm::reflection::K;
pub(crate) use r_engine_vm::reflection::NameId;
pub(crate) use r_engine_vm::reflection::Reflection;
pub(crate) use r_engine_vm::value::Value;
pub(crate) use r_engine_engine::in_engine::Engine;
pub(crate) use r_engine_engine::in_engine::State;
