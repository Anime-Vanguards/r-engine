//! Shared style and layout state used by GUI layout, input and recording.

use crate::{boundary, luau_profile, profile, reflection, value};
use crate::dom::in_base::InstanceId;
use crate::reflection::{ClassId, NameId, Reflection};
use crate::{in_engine, profiler, signal};
use in_engine::{Engine, Hooks, State};

pub mod styles;

pub mod cost {
    pub mod in_gui;
    pub use in_gui::*;
}

pub mod instance {
    use crate::gui_state::{InstanceId, NameId, Reflection, State, value::Str};
    use crate::signal::in_base::SignalId;
    pub(crate) use crate::instance::*;
    pub(crate) use crate::scene::instance::in_world::raw_set;
    pub mod in_gui;
}

mod lua {
    pub(crate) use crate::lua::*;
    pub(crate) use crate::runtime::lua::{actors, types};
    pub mod convert {
        pub(crate) use crate::lua::convert::*;
        pub(crate) use crate::runtime::lua::convert::to_lua;
    }
}

pub mod scheduler {
    use crate::gui_state::{Engine, profile};
    use r_engine_kinds::scheduler::in_kinds::QueuedJob;
    pub(crate) use crate::scheduler::*;
    pub mod in_gui;
}

pub mod services {
    pub(crate) use crate::services::in_engine::{Behaviors, MethodFn, getter, method};
    pub mod players {
        pub mod in_gui;
        pub(crate) use in_gui::idle;
    }
    pub mod query {
        pub(crate) use r_engine_kinds::services::query::in_kinds;
        pub mod in_gui;
        pub(crate) use in_gui::MAX_STEPS;
    }
}
