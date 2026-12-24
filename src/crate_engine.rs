//! The crate r-engine-engine, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_base::alloc;
pub mod animation {
    pub use r_engine_kinds::animation::in_kinds;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::animation::in_kinds::TrackMsg;
}
pub mod boot_pack {
    pub use r_engine_kinds::boot_pack::*;
    #[allow(unused_imports)] pub(crate) use r_engine_project::boot_pack::in_project::has_file;
}
pub use r_engine_base::boundary;
pub mod census;
pub use r_engine_base::client_profile;
pub use r_engine_base::content_id;
pub use r_engine_base::cost;
pub use r_engine_base::data;
pub mod derived {
    pub use r_engine_base::derived::in_base;
    #[doc(hidden)]
    pub mod in_engine;
    #[allow(unused_imports)] pub(crate) use crate::derived::in_engine::DerivedViews;
    #[allow(unused_imports)] pub(crate) use crate::derived::in_engine::changed_views;
    #[allow(unused_imports)] pub(crate) use crate::derived::in_engine::material_variant_properties;
    #[allow(unused_imports)] pub(crate) use r_engine_base::derived::in_base::AttachmentEvents;
    #[allow(unused_imports)] pub(crate) use r_engine_base::derived::in_base::Companions;
    #[allow(unused_imports)] pub(crate) use r_engine_base::derived::in_base::MATERIAL_PHYSICAL_PROPERTIES;
    #[allow(unused_imports)] pub(crate) use r_engine_base::derived::in_base::ReadFn;
    #[allow(unused_imports)] pub(crate) use r_engine_base::derived::in_base::VariantNames;
    #[allow(unused_imports)] pub(crate) use r_engine_base::derived::in_base::ViewEvents;
    #[allow(unused_imports)] pub(crate) use r_engine_base::derived::in_base::material_variant_physics;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
}
pub mod dom;
#[doc(hidden)]
pub mod editable;
pub mod emulator;
pub use r_engine_base::env_track;
pub mod fetches {
    pub use r_engine_kinds::fetches::in_kinds;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::fetches::in_kinds::Download;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::fetches::in_kinds::Prepare;
}
pub use r_engine_base::files;
pub mod gui {
    pub mod features {
        pub use r_engine_kinds::gui::features::in_kinds;
    }
    pub mod hit {
        pub use r_engine_kinds::gui::hit::in_kinds;
        pub mod world {
            pub use r_engine_kinds::gui::hit::world::in_kinds;
        }
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::gui::hit::in_kinds::Hits;
    }
    #[doc(hidden)]
    pub mod in_engine;
    pub mod layers {
        pub use r_engine_kinds::gui::layers::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::gui::layers::in_kinds::LayerOrder;
    }
    pub mod layout;
    pub mod num {
        pub use r_engine_kinds::gui::num::in_kinds;
    }
    pub mod path2d_layout {
        pub use r_engine_kinds::gui::path2d_layout::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::gui::path2d_layout::in_kinds::Frames;
    }
    pub mod styled {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::gui::styled::in_engine::Seen;
        #[allow(unused_imports)] pub(crate) use crate::gui::styled::in_engine::seen_get;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::styles;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    }
    pub mod text {
        pub use r_engine_kinds::gui::text::*;
        #[doc(hidden)]
        pub mod in_engine;
        pub use crate::gui::text::in_engine::StudioText;
        pub use crate::gui::text::in_engine::TextLayouter;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::gui::num::in_kinds::f32r;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::gui::num::in_kinds::lmax;
    }
    #[allow(unused_imports)] pub(crate) use crate::gui::in_engine::Gui;
    #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
}
pub use r_engine_base::hostcall;
pub use r_engine_base::in_base;
#[doc(hidden)]
pub mod in_engine;
pub mod instance;
pub mod launch {
    pub use r_engine_base::launch::in_base;
    pub use r_engine_project::launch::in_project;
}
pub mod loopback {
    pub mod bridge;
    #[doc(hidden)]
    pub mod in_engine;
    pub use r_engine_kinds::loopback::in_kinds;
    pub mod lazy {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::dom::flags;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use crate::loopback::in_engine::Endpoint;
        #[allow(unused_imports)] pub(crate) use crate::loopback::lazy::in_engine::materialized;
        #[allow(unused_imports)] pub(crate) use crate::loopback::lazy::in_engine::take_fresh;
        #[allow(unused_imports)] pub(crate) use crate::loopback::lazy::in_engine::take_other;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
        pub use r_engine_kinds::loopback::lazy::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::lazy::in_kinds::Lazy;
    }
    pub mod regions {
        pub use r_engine_kinds::loopback::regions::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::regions::in_kinds::Regions;
    }
    pub mod remotes {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::loopback::bridge::Bridge;
        #[allow(unused_imports)] pub(crate) use crate::loopback::remotes::in_engine::Remotes;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::signal::in_base::SignalId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        pub use r_engine_kinds::loopback::remotes::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::remotes::in_kinds::HeldCall;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::remotes::in_kinds::Queue;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::wire::in_kinds::Wire;
    }
    pub mod replicate {
        #[doc(hidden)]
        pub mod in_engine;
        pub use r_engine_kinds::loopback::replicate::in_kinds;
        #[doc(hidden)]
        pub mod streaming;
        #[allow(unused_imports)] pub(crate) use crate::dom::flags;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::loopback::bridge::Bridge;
        #[allow(unused_imports)] pub(crate) use crate::loopback::bridge::Msg;
        #[allow(unused_imports)] pub(crate) use crate::loopback::bridge::Node;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_engine::Change;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_engine::Filter;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_engine::Held;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_engine::HiddenTable;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_engine::Ranks;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_engine::Views;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_engine::Withheld;
        #[allow(unused_imports)] pub(crate) use crate::loopback::replicate::in_engine::mark;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::Hidden;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::NONE_ID;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::NOT_REPLICATED;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::To;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::Unresolved;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::VIEWS_CACHE_MASK;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::VIEWS_CACHE_SIZE;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::stays_on_server;
    }
    pub mod sendable {
        pub use r_engine_kinds::loopback::sendable::*;
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::loopback::sendable::in_engine::Making;
        #[allow(unused_imports)] pub(crate) use crate::loopback::sendable::in_engine::SMsg;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::wire::in_kinds::Wire;
    }
    pub mod thread;
    pub mod wire {
        pub use r_engine_kinds::loopback::wire::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::wire::in_kinds::Wire;
    }
    #[allow(unused_imports)] pub(crate) use crate::emulator::Emulator;
    #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use crate::loopback::bridge::Bridge;
    #[allow(unused_imports)] pub(crate) use crate::loopback::in_engine::Endpoint;
    #[allow(unused_imports)] pub(crate) use crate::loopback::in_engine::Link;
    #[allow(unused_imports)] pub(crate) use crate::loopback::in_engine::release;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::in_kinds::ServerTimes;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
}
pub mod lua;
pub mod luau_profile {
    pub use r_engine_base::luau_profile::*;
    #[doc(hidden)]
    pub mod in_engine;
    pub use crate::luau_profile::in_engine::ApiCall;
    pub use crate::luau_profile::in_engine::engine_step;
    pub use crate::luau_profile::in_engine::install;
    pub use crate::luau_profile::in_engine::install_server;
    pub use crate::luau_profile::in_engine::mark_frames;
    pub use crate::luau_profile::in_engine::set_phase;
}
pub use r_engine_base::lune_json;
pub mod meshes_collision {
    pub use r_engine_kinds::meshes_collision::*;
    #[doc(hidden)]
    pub mod in_engine;
    pub mod ray {
        pub use r_engine_kinds::meshes_collision::ray::in_kinds;
    }
    pub mod saved {
        pub use r_engine_kinds::meshes_collision::saved::in_kinds;
    }
    #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
    pub use crate::meshes_collision::in_engine::Meshes;
    #[allow(unused_imports)] pub(crate) use crate::meshes_collision::in_engine::cached;
    #[allow(unused_imports)] pub(crate) use crate::meshes_collision::in_engine::cloned;
    #[allow(unused_imports)] pub(crate) use crate::meshes_collision::in_engine::loaded;
    pub use crate::meshes_collision::in_engine::mass;
    #[allow(unused_imports)] pub(crate) use crate::meshes_collision::in_engine::query_bounds;
    pub use crate::meshes_collision::in_engine::receive;
    #[allow(unused_imports)] pub(crate) use crate::meshes_collision::in_engine::received;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::meshes_collision::created::Created;
    #[allow(unused_imports)] pub(crate) use r_engine_project::project::plan::in_project::Unmodeled;
}
pub use r_engine_base::microprofile;
pub mod mount {
    #[doc(hidden)]
    pub mod in_engine;
    #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use crate::mount::in_engine::DomTemplate;
    #[allow(unused_imports)] pub(crate) use crate::project;
    pub use r_engine_project::mount::in_project;
    #[allow(unused_imports)] pub(crate) use r_engine_project::mount::in_project::Project;
    #[allow(unused_imports)] pub(crate) use r_engine_project::mount::in_project::ProjectSpec;
}
pub mod output {
    pub use r_engine_base::output::*;
    #[doc(hidden)]
    pub mod in_engine;
    pub use crate::output::in_engine::Forward;
    pub use crate::output::in_engine::Output;
}
pub mod path2d {
    pub use r_engine_kinds::path2d::in_kinds;
}
pub mod player_scripts {
    pub use r_engine_kinds::player_scripts::in_kinds;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::player_scripts::in_kinds::Defaults;
}
pub use r_engine_base::profile;
pub mod profiler;
pub mod project {
    pub use r_engine_project::project::*;
    #[doc(hidden)]
    pub mod in_engine;
    pub use r_engine_kinds::project::in_kinds;
    #[cfg(feature = "bundles")]
    pub mod model_assets {
        pub use r_engine_project::project::model_assets::*;
        /// Isolated in its own leaf module so changing `OUT_DIR/conversion_digest.rs` only dirties one
        /// tiny codegen unit instead of propagating through `model_assets` via ThinLTO.
        pub mod conversion_digest;
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::dom::flags;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        pub use crate::project::model_assets::in_engine::BundleStore;
        pub use crate::project::model_assets::in_engine::Decoding;
        pub use crate::project::model_assets::in_engine::LoadedPlan;
        pub use crate::project::model_assets::in_engine::LoadedPlans;
        pub use crate::project::model_assets::in_engine::ModelAssets;
        pub use crate::project::model_assets::in_engine::alias_source;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::asset_file;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::clear_root;
        pub use crate::project::model_assets::in_engine::conversion_digest;
        pub use crate::project::model_assets::in_engine::convert_file;
        pub use crate::project::model_assets::in_engine::converted_key;
        pub use crate::project::model_assets::in_engine::folder;
        pub use crate::project::model_assets::in_engine::forget_stale_bundles;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::import_from;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::import_from_plans;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::import_root;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::import_root_plans;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::install;
        pub use crate::project::model_assets::in_engine::keep;
        pub use crate::project::model_assets::in_engine::keep_bundles;
        pub use crate::project::model_assets::in_engine::keep_bundles_in;
        pub use crate::project::model_assets::in_engine::kept_plan;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::kept_unless_noted;
        pub use crate::project::model_assets::in_engine::loaded_key;
        pub use crate::project::model_assets::in_engine::loaded_plan;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::made_here;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::mark_above;
        pub use crate::project::model_assets::in_engine::place_all;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::plan_downloaded;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::plan_for;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::plans_in_order;
        pub use crate::project::model_assets::in_engine::prepare_ahead;
        pub use crate::project::model_assets::in_engine::read_plan;
        pub use crate::project::model_assets::in_engine::remember;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::root_plans;
        pub use crate::project::model_assets::in_engine::share_aliases;
        pub use crate::project::model_assets::in_engine::stop;
        #[allow(unused_imports)] pub(crate) use crate::project::model_assets::in_engine::tagged_waiting;
        pub use crate::project::model_assets::in_engine::tags_for;
        pub use crate::project::model_assets::in_engine::take_aliases;
        pub use crate::project::model_assets::in_engine::warm;
        #[allow(unused_imports)] pub(crate) use crate::project::plan::ModelPlan;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_project::project::ModelAssetsOverride;
        #[allow(unused_imports)] pub(crate) use r_engine_project::project::decode_model;
        #[allow(unused_imports)] pub(crate) use r_engine_project::project::project_setting;
        #[allow(unused_imports)] pub(crate) use rustc_hash::FxHashMap;
        #[allow(unused_imports)] pub(crate) use rustc_hash::FxHashSet;
        #[allow(unused_imports)] pub(crate) use std::path::Path;
        #[allow(unused_imports)] pub(crate) use std::path::PathBuf;
    }
    pub mod plan;
    #[allow(unused_imports)] pub(crate) use crate::dom::flags;
    #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
    #[allow(unused_imports)] pub(crate) use crate::instance as core;
    pub use crate::project::in_engine::ProjectState;
    pub use crate::project::in_engine::SnapshotPlan;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::apply_meta;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::apply_node_values;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::apply_node_values_as;
    pub use crate::project::in_engine::apply_studio_names;
    pub use crate::project::in_engine::begin_root_listings;
    pub use crate::project::in_engine::bundle_waits;
    pub use crate::project::in_engine::convert_model;
    pub use crate::project::in_engine::end_root_listings;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::ensure_child;
    pub use crate::project::in_engine::find_child;
    pub use crate::project::in_engine::find_module_by_path;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::in_project;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::instantiate_model;
    pub use crate::project::in_engine::instantiate_snapshot;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::keep_listing;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::last_child;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::lighting_given;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::listed_target;
    pub use crate::project::in_engine::load_model;
    pub use crate::project::in_engine::load_snapshot;
    pub use crate::project::in_engine::materialize;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::mount_beside_service;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::mount_child_nodes;
    pub use crate::project::in_engine::mount_children;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::mount_directory;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::mount_directory_as;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::mount_file;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::mount_http;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::mount_plain_directory_as;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::mount_project_node;
    pub use crate::project::in_engine::mount_stand_in_packages;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::mounted_plan;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::names_made;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::nested_project;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::note_rojo_id;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::note_rojo_ref;
    pub use crate::project::in_engine::placeholder_used;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::plain_directory_on_service;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::read_meta;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::read_project_file;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::rename;
    pub use crate::project::in_engine::repo_path;
    pub use crate::project::in_engine::resolve_rojo_refs;
    pub use crate::project::in_engine::share_studio;
    pub use crate::project::in_engine::snapshot_plan_path;
    pub use crate::project::in_engine::snapshot_service;
    pub use crate::project::in_engine::studio_share;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::take_node_class;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::take_place_class;
    pub use crate::project::in_engine::take_studio;
    pub use crate::project::in_engine::use_studio_hierarchy;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::warn_notes;
    #[allow(unused_imports)] pub(crate) use crate::project::in_engine::with_ignored;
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
    #[allow(unused_imports)] pub(crate) use crate::services;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::KClass;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    pub use r_engine_kinds::project::in_kinds::SPARE_ROOT_LISTINGS;
    #[allow(unused_imports)] pub(crate) use r_engine_project::project::ignore_paths::IgnoreRule;
}
pub mod record {
    pub mod encode {
        pub use r_engine_project::record::encode::in_project;
    }
    #[doc(hidden)]
    pub mod in_engine;
    pub mod run {
        pub use r_engine_kinds::record::run::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::record::run::in_kinds::RUN_STACK;
    }
    #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use crate::record::in_engine::attribute_variant;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
}
pub use r_engine_base::reflection;
pub use r_engine_project::rojo;
pub mod scheduler;
pub mod scripts;
pub mod services {
    pub mod accessories {
        pub use r_engine_kinds::services::accessories::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::accessories::in_kinds::Accessories;
    }
    pub mod audio {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use crate::services::audio::in_engine::Audio;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        pub use r_engine_kinds::services::audio::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::audio::in_kinds::Action;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::audio::in_kinds::Curve;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::audio::in_kinds::Later;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::audio::in_kinds::Names;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::audio::in_kinds::Player;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::audio::in_kinds::Wiring;
    }
    pub mod clock {
        pub use r_engine_kinds::services::clock::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::clock::in_kinds::mounted;
    }
    pub mod collections {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::services::collections::in_engine::Collections;
        #[allow(unused_imports)] pub(crate) use crate::services::collections::in_engine::visit_instance_refs;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::query::in_kinds::Selector;
    }
    pub mod context_actions {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use crate::services::context_actions::in_engine::Actions;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::EnumItemId;
        pub use r_engine_kinds::services::context_actions::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::context_actions::in_kinds::Binding;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::context_actions::in_kinds::Names;
    }
    pub mod core_settings {
        pub use r_engine_kinds::services::core_settings::in_kinds;
    }
    #[doc(hidden)]
    pub mod in_engine;
    pub use r_engine_kinds::services::in_kinds;
    pub use r_engine_luacore::services::in_luacore;
    pub mod localization {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::services::localization::in_engine::Automatic;
        #[allow(unused_imports)] pub(crate) use crate::services::localization::in_engine::Localization;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        pub use r_engine_kinds::services::localization::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::localization::in_kinds::Bytes;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::localization::in_kinds::Entries;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::localization::in_kinds::Names;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::localization::in_kinds::Scope;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::localization::in_kinds::Table;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::localization::in_kinds::context_score;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::localization::in_kinds::locale;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::localization::in_kinds::parse_contents;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::localization::in_kinds::parse_template;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::localization::in_kinds::reads_source;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::localization::in_kinds::translation;
    }
    pub mod pathfinding {
        pub use r_engine_kinds::services::pathfinding::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::pathfinding::in_kinds::Known;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::pathfinding::in_kinds::Request;
    }
    pub mod physics {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::services::physics::in_engine::Groups;
        #[allow(unused_imports)] pub(crate) use crate::services::physics::in_engine::query_mask;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        pub use r_engine_kinds::services::physics::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::physics::in_kinds::Owner;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::physics::in_kinds::Registry;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::physics::in_kinds::Snapshot;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
        #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::raise;
    }
    pub mod players {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::services::players::in_engine::kicked_itself;
        #[allow(unused_imports)] pub(crate) use crate::services::players::in_engine::set_world;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        pub use r_engine_kinds::services::players::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::players::in_kinds::Departures;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::players::in_kinds::Kick;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::players::in_kinds::OWN_KICK_FRAMES;
    }
    pub mod query {
        pub use r_engine_kinds::services::query::in_kinds;
    }
    pub mod reflection_data {
        pub use r_engine_base::services::reflection_data::in_base;
        #[allow(unused_imports)] pub(crate) use r_engine_base::services::reflection_data::in_base::caps_of;
        pub use r_engine_kinds::services::reflection_data::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::reflection_data::in_kinds::IDENTITY_4_CAPS;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::reflection_data::in_kinds::PLUGIN_CAPS;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::reflection_data::in_kinds::SCRIPT_CAPS;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::reflection_data::in_kinds::first_lacking;
    }
    pub mod settings {
        pub use r_engine_kinds::services::settings::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::settings::in_kinds::is_root;
    }
    pub mod starting {
        pub use r_engine_kinds::services::starting::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::starting::in_kinds::Starting;
    }
    pub mod tools {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::services::tools::in_engine::Tools;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        pub use r_engine_kinds::services::tools::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::tools::in_kinds::Held;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::tools::in_kinds::Names;
    }
    pub mod tween {
        pub use r_engine_kinds::services::tween::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::tween::in_kinds::BlendSpec;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::tween::in_kinds::EaseDirection;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::tween::in_kinds::EaseStyle;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::tween::in_kinds::Shared;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::tween::in_kinds::blend_fast;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::tween::in_kinds::blend_spec;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::tween::in_kinds::ease_fast;
    }
    pub mod video_frame {
        pub use r_engine_kinds::services::video_frame::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::video_frame::in_kinds::Videos;
    }
    #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
    #[allow(unused_imports)] pub(crate) use crate::instance as core;
    #[allow(unused_imports)] pub(crate) use crate::lua::Args;
    #[allow(unused_imports)] pub(crate) use crate::services::in_engine::Behaviors;
    #[allow(unused_imports)] pub(crate) use crate::services::in_engine::CollectionState;
    #[allow(unused_imports)] pub(crate) use crate::services::in_engine::find_service;
    #[allow(unused_imports)] pub(crate) use crate::services::in_engine::in_data_model;
    #[allow(unused_imports)] pub(crate) use crate::services::in_engine::note_tag;
    #[allow(unused_imports)] pub(crate) use crate::services::in_engine::tag_added;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
    #[allow(unused_imports)] pub(crate) use r_engine_base::signal::in_base::SignalId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::in_kinds::CoreGuiSwitches;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::in_kinds::GamepadBrand;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::in_kinds::TopBar;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::in_kinds::find;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::services::in_kinds::topbar_band_start;
    #[allow(unused_imports)] pub(crate) use r_engine_luacore::lua::in_luacore::Flow;
}
pub mod signal;
pub mod sort {
    pub use r_engine_base::sort::*;
    #[allow(unused_imports)] pub(crate) use r_engine_base::sort::order::by;
    #[allow(unused_imports)] pub(crate) use r_engine_base::sort::order::by_key;
}
pub use r_engine_base::sound_length;
pub mod sound_wave {
    pub use r_engine_base::sound_wave::*;
    #[doc(hidden)]
    pub mod in_engine;
    pub use crate::sound_wave::in_engine::WaveInEngine;
    pub use crate::sound_wave::in_engine::mono;
    #[allow(unused_imports)] pub(crate) use std::io::Cursor;
    #[allow(unused_imports)] pub(crate) use symphonia::core::codecs::CodecParameters;
    #[allow(unused_imports)] pub(crate) use symphonia::core::codecs::audio::AudioDecoderOptions;
    #[allow(unused_imports)] pub(crate) use symphonia::core::formats::FormatOptions;
    #[allow(unused_imports)] pub(crate) use symphonia::core::formats::probe::Hint;
    #[allow(unused_imports)] pub(crate) use symphonia::core::io::MediaSourceStream;
    #[allow(unused_imports)] pub(crate) use symphonia::core::io::MediaSourceStreamOptions;
    #[allow(unused_imports)] pub(crate) use symphonia::core::meta::MetadataOptions;
}
pub mod styles {
    pub mod cast {
        pub use r_engine_kinds::styles::cast::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::cast::in_kinds::Styled;
    }
    pub mod codec {
        pub use r_engine_kinds::styles::codec::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::codec::in_kinds::Transition;
    }
    #[doc(hidden)]
    pub mod in_engine;
    pub use r_engine_kinds::styles::in_kinds;
    pub mod pseudo {
        pub use r_engine_kinds::styles::pseudo::in_kinds;
    }
    pub mod query;
    pub mod resolve {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::styles::resolve::in_engine::Pass;
        #[allow(unused_imports)] pub(crate) use crate::styles::transition;
        #[allow(unused_imports)] pub(crate) use crate::styles::transition::Running;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::in_kinds::Names;
        pub use r_engine_kinds::styles::resolve::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::resolve::in_kinds::HeldSignals;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::resolve::in_kinds::PassScratch;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::resolve::in_kinds::Prop;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::resolve::in_kinds::PseudoGroup;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::resolve::in_kinds::RuleApplied;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::resolve::in_kinds::RunKey;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::resolve::in_kinds::StyleStore;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::selector::in_kinds::Group;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::selector::in_kinds::Selector;
    }
    pub mod selector {
        pub use r_engine_kinds::styles::selector::in_kinds;
    }
    #[doc(hidden)]
    pub mod transition;
    #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
    #[allow(unused_imports)] pub(crate) use crate::styles::in_engine::Styles;
    #[allow(unused_imports)] pub(crate) use crate::styles::in_engine::in_data_model_root;
    #[allow(unused_imports)] pub(crate) use crate::styles::in_engine::pseudo;
    #[allow(unused_imports)] pub(crate) use crate::styles::in_engine::styled;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::in_kinds::Names;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::in_kinds::view;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::styles::pseudo::in_kinds::Pseudo;
}
pub use r_engine_base::testing;
pub use r_engine_base::timing;
pub use r_engine_kinds::text_measure;
pub mod trace;
pub use r_engine_base::value;
pub use r_engine_base::video_info;
pub use r_engine_base::vm_assert;
pub mod watchdog {
    pub use r_engine_base::watchdog::*;
    #[doc(hidden)]
    pub mod in_engine;
    pub use crate::watchdog::in_engine::ScriptTimeout;
    pub use crate::watchdog::in_engine::enter;
    pub use crate::watchdog::in_engine::point;
}
pub mod world {
    pub use r_engine_kinds::world::aero;
    pub mod broadphase {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::dom::Dom;
        #[allow(unused_imports)] pub(crate) use crate::dom::flags;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::world::broadphase::in_engine::Spatial;
        #[allow(unused_imports)] pub(crate) use crate::world::broadphase::in_engine::mesh_bounds_changed;
        #[allow(unused_imports)] pub(crate) use crate::world::broadphase::in_engine::part_moved;
        #[allow(unused_imports)] pub(crate) use crate::world::broadphase::in_engine::stored;
        #[allow(unused_imports)] pub(crate) use crate::world::grid;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        pub use r_engine_kinds::world::broadphase::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::broadphase::in_kinds::Change;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::broadphase::in_kinds::Entry;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::broadphase::in_kinds::NONE;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::broadphase::in_kinds::Names;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::broadphase::in_kinds::Pending;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::broadphase::in_kinds::Place;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::broadphase::in_kinds::WATCH_GEOMETRY;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::broadphase::in_kinds::WATCH_RANK;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::broadphase::in_kinds::WATCH_SIZE;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::broadphase::in_kinds::WorldIndex;
        #[allow(unused_imports)] pub(crate) use r_engine_solver::world::grid::Filing;
    }
    pub mod camera {
        pub use r_engine_kinds::world::camera::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::camera::in_kinds::Cameras;
    }
    pub mod camera_moves {
        pub use r_engine_kinds::world::camera_moves::in_kinds;
    }
    pub mod camera_state {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::world::camera_state::in_engine::CameraState;
        #[allow(unused_imports)] pub(crate) use crate::world::camera_state::in_engine::CameraStates;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    }
    pub mod character_mood {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use crate::world::character_mood::in_engine::Mood;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        pub use r_engine_kinds::world::character_mood::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::character_mood::in_kinds::Bound;
    }
    pub mod character_sounds {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use crate::world::character_sounds::in_engine::Characters;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        pub use r_engine_kinds::world::character_sounds::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::character_sounds::in_kinds::Bound;
    }
    pub use r_engine_solver::world::convex;
    pub mod default_listener {
        pub use r_engine_kinds::world::default_listener::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::default_listener::in_kinds::DefaultListener;
    }
    pub mod frame {
        pub use r_engine_base::world::frame::in_base;
        #[allow(unused_imports)] pub(crate) use r_engine_base::world::frame::in_base::from_affine;
        pub use r_engine_kinds::world::frame::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::frame::in_kinds::affine_of;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::frame::in_kinds::cframe_value;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::frame::in_kinds::to_affine;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::frame::in_kinds::vector_of;
        pub use r_engine_project::world::frame::in_project;
    }
    pub mod gravity {
        pub use r_engine_kinds::world::gravity::compound;
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Hooks;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::world::frame;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_engine::added_foci;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_engine::anchored_point_velocity;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_engine::hold;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_engine::part_local_point;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_engine::publish;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_engine::publish_invalid_rotation;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_engine::requested_foci;
        #[allow(unused_imports)] pub(crate) use crate::world::gravity::in_engine::take_motion;
        #[allow(unused_imports)] pub(crate) use crate::world::joints;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::compound::CompoundMass;
        pub use r_engine_kinds::world::gravity::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::Dispatch;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::Focus;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::Gravity;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::Input;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::MASS_MIN_SIZE;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::MassParts;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::PendingImpulse;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::STALE_STEP;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::Setup;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::flight_momentum;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::gravity::in_kinds::scaled_inertia;
        pub use r_engine_solver::world::gravity::in_solver;
        #[allow(unused_imports)] pub(crate) use r_engine_solver::world::gravity::in_solver::Body;
        #[allow(unused_imports)] pub(crate) use r_engine_solver::world::gravity::in_solver::Motion;
    }
    pub use r_engine_solver::world::grid;
    pub mod humanoid {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::world::humanoid::in_engine::Humanoids;
        #[allow(unused_imports)] pub(crate) use crate::world::humanoid::in_engine::unsaved;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        pub use r_engine_kinds::world::humanoid::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::humanoid::in_kinds::Corpse;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::humanoid::in_kinds::Kept;
    }
    #[doc(hidden)]
    pub mod in_engine;
    pub use r_engine_kinds::world::in_kinds;
    pub mod interact {
        pub use r_engine_kinds::world::interact::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::interact::in_kinds::Interact;
    }
    pub mod joints {
        #[doc(hidden)]
        pub mod in_engine;
        pub use r_engine_kinds::world::joints::in_kinds;
        #[doc(hidden)]
        pub mod listed;
        pub mod unread {
            #[doc(hidden)]
            pub mod in_engine;
            #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
            #[allow(unused_imports)] pub(crate) use crate::world::joints::unread::in_engine::Unread;
            #[allow(unused_imports)] pub(crate) use crate::world::joints::unread::in_engine::read_within;
            #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        }
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::instance as core;
        #[allow(unused_imports)] pub(crate) use crate::world::frame;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::Joints;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::Setup;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::anchored;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::assembly_parts;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::attachments;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::ensure_scanned;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::grid_root;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::is_anchored;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::link_count;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::made_in_place;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::mass_changed;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::published_assembly;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::reference;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::root_first;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::root_part;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::rotate_parts;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::setup_of;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::stored;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::unsaved_angle;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::in_engine::world_root;
        #[allow(unused_imports)] pub(crate) use crate::world::joints::listed::CONSTRAINT;
        #[allow(unused_imports)] pub(crate) use glam::Affine3A;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Body;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Edge;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::EdgeCache;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::EdgeKind;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Flip;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Hang;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Indexed;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Kind;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Later;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Memo;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Moving;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::PairLinks;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::PartJoints;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Pending;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Point;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::REFRESHED_CENTRES;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::Refreshed;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::SiblingOrder;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::clean_flip;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::counted;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::inverse;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::keeping;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::motor_transform;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::pair_key;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::pair_order;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::sides;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::step;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::joints::in_kinds::turn_z;
        pub use r_engine_kinds::world::joints::watch;
    }
    pub mod navigation {
        pub use r_engine_kinds::world::navigation::in_kinds;
    }
    pub mod ownership {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::loopback::bridge::Bridge;
        #[allow(unused_imports)] pub(crate) use crate::world::joints;
        #[allow(unused_imports)] pub(crate) use crate::world::ownership::in_engine::Ownership;
        #[allow(unused_imports)] pub(crate) use crate::world::ownership::in_engine::simulates_for_server;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        pub use r_engine_kinds::world::ownership::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::ownership::in_kinds::Buffered;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::ownership::in_kinds::Grant;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::ownership::in_kinds::Motion;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::ownership::in_kinds::Packet;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::ownership::in_kinds::SERVER_WRITE_HOLD;
    }
    pub mod part_sensor {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::world::part_sensor::in_engine::Names;
        #[allow(unused_imports)] pub(crate) use crate::world::query;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        pub use r_engine_kinds::world::part_sensor::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::part_sensor::in_kinds::Inputs;
    }
    pub mod parts {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::world::joints;
        #[allow(unused_imports)] pub(crate) use crate::world::parts::in_engine::no_collision_ends;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    }
    pub mod physics;
    pub mod query {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance_id;
        #[allow(unused_imports)] pub(crate) use crate::world::query::in_engine::Filter;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::broadphase::in_kinds::Entry;
        pub use r_engine_kinds::world::query::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::query::in_kinds::ShapeNames;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::query::in_kinds::Solid;
    }
    pub mod sound {
        #[doc(hidden)]
        pub mod in_engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
        #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
        #[allow(unused_imports)] pub(crate) use crate::world::sound::in_engine::Sounds;
        #[allow(unused_imports)] pub(crate) use crate::world::sound::in_engine::copied;
        #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
        #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
        pub use r_engine_kinds::world::sound::in_kinds;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::sound::in_kinds::Change;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::sound::in_kinds::Listener;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::sound::in_kinds::Names;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::sound::in_kinds::Playback;
        #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::sound::in_kinds::read_of;
    }
    #[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
    #[allow(unused_imports)] pub(crate) use crate::in_engine::State;
    #[allow(unused_imports)] pub(crate) use crate::world::in_engine::world_cframe;
    #[allow(unused_imports)] pub(crate) use crate::world::in_engine::world_root_of;
    #[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::in_kinds::Holder;
    #[allow(unused_imports)] pub(crate) use r_engine_kinds::world::in_kinds::WorldEvent;
    pub use r_engine_kinds::world::terrain;
    pub use r_engine_kinds::world::wireframe;
}
#[allow(unused_imports)] pub(crate) use ::mlua;
#[allow(unused_imports)] pub(crate) use crate::dom::Dom;
#[allow(unused_imports)] pub(crate) use crate::emulator::Emulator;
#[allow(unused_imports)] pub(crate) use crate::in_engine::Engine;
#[allow(unused_imports)] pub(crate) use crate::in_engine::Hooks;
#[allow(unused_imports)] pub(crate) use crate::in_engine::State;
#[allow(unused_imports)] pub(crate) use crate::in_engine::log_line;
#[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::ClockTapeStart;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::EMPTY_PROPERTY_NAME;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::EXTENSIONS;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::Extension;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::HookTable;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::LOG_HISTORY_CAP;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::LogEntry;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::LogLine;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::MotionHooks;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::Options;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::RunContext;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::ScriptError;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::ScriptResult;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::UnemulatedMode;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::Watch;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::World;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::client_error_text;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::script_error_trace;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::stack_frames;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::state_dir;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::try_state_dir;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::KClass;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
#[allow(unused_imports)] pub(crate) use r_engine_base::value::Str;
#[allow(unused_imports)] pub(crate) use r_engine_base::value::Value;
#[allow(unused_imports)] pub(crate) use rustc_hash::FxHashMap;
#[allow(unused_imports)] pub(crate) use std::any::Any;
#[allow(unused_imports)] pub(crate) use std::cell::Cell;
#[allow(unused_imports)] pub(crate) use std::cell::OnceCell;
#[allow(unused_imports)] pub(crate) use std::cell::RefCell;
#[allow(unused_imports)] pub(crate) use std::rc::Rc;
#[allow(unused_imports)] pub(crate) use std::sync::Arc;
