//! Sound state, character sounds and terrain access shared by the subsystem crates.

use r_engine_vm::{content_id, reflection, sort, value};
use r_engine_vm::dom::in_base::InstanceId;
use r_engine_vm::in_base::state_dir;
use r_engine_vm::reflection::{ClassId, NameId, Reflection};
use crate::{dom, fetches, in_engine, scheduler};
use in_engine::{Engine, State};
use r_engine_kinds::player_scripts::in_kinds as player_scripts;
use crate::files;

pub mod sound_length;

pub mod cost {
    pub use r_engine_vm::cost::*;
    #[doc(hidden)]
    pub mod in_sound;
    pub use in_sound::*;
}

pub mod instance {
    use crate::playback::{Reflection, State};
    use r_engine_luacore::instance::in_luacore::{MOVE_SOUNDS, SCRATCH_CAP};
    pub(crate) use crate::instance::*;
    pub(crate) use crate::scene::instance::in_world::raw_set;
    pub mod in_sound;
}

pub mod loopback {
    pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
    pub mod remotes {
        use super::Side;
        use crate::playback::{Engine, InstanceId, value::Value};
        use crate::loopback::bridge::Msg;
        use r_engine_kinds::loopback::replicate::in_kinds::To;
        pub mod in_sound;
        pub(crate) use in_sound::fire_on_copies;
    }
    pub mod replicate {
        pub(crate) use crate::loopback::replicate::in_engine::Change;
    }
}

pub mod lua {
    pub use crate::lua::*;
    pub mod instance {
        pub mod in_sound {
            pub use crate::scene::instance::in_world::set_property;
        }
        pub(crate) use in_sound::set_property;
    }
    pub mod stubs {
        pub mod in_sound;
    }
    pub mod types {
        pub(crate) use r_engine_kinds::lua::types::in_kinds::LEnumItem;
    }
}

mod meshes {
}

mod meshes_collision {
}

pub mod services {
    pub(crate) use crate::services::in_engine::GetterFn;
    pub mod tools {
        use crate::playback::{InstanceId, State};
        use crate::loopback::bridge::Msg;
        use r_engine_kinds::loopback::bridge::in_kinds::ToolAct;
        pub mod in_sound;
    }
}

pub mod world {
    pub(crate) use crate::scene::world::*;
    pub(crate) use crate::world::in_engine::model_pivot;
    mod camera {
        pub(crate) use crate::world::camera::in_engine::cast_name;
        pub(crate) use crate::spatial::world::camera::in_physics::float_argument;
    }
    mod character_mood {
        pub(crate) use crate::scene::world::character_mood::in_world::changed;
    }
    pub mod character_sounds;
    mod parts {
    }
    pub mod sound;
    pub mod terrain {
        pub(crate) use crate::scene::world::terrain::*;
        pub mod in_sound;
    }
}
