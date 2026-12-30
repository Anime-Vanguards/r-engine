//! Remote calls and events over the loopback wire format.

pub(crate) use r_engine_engine::cost;
pub(crate) use r_engine_engine::dom;
pub(crate) use r_engine_engine::instance;
pub mod lua {
    pub(crate) use r_engine_engine::lua::*;
    pub mod arguments {
        pub(crate) use r_engine_engine::lua::arguments::in_engine::object_cast;
    }
    pub(crate) use r_engine_engine::runtime::lua::bindable;
    pub mod convert {
        pub(crate) use r_engine_engine::runtime::lua::convert::in_script::to_lua;
    }
    pub(crate) use r_engine_engine::runtime::lua::modules;
    pub mod stubs {
        pub(crate) use r_engine_engine::playback::lua::stubs::in_sound::STUBS;
    }
    pub(crate) use r_engine_engine::dispatch::lua::in_services::wrapped;
}
pub(crate) use r_engine_engine::scheduler;
pub(crate) use r_engine_engine::dispatch::services;
pub(crate) use r_engine_engine::signal;
pub(crate) use r_engine_engine::value;
pub(crate) use r_engine_engine::dom::in_base::InstanceId;
pub(crate) use r_engine_engine::reflection::ClassId;
pub(crate) use r_engine_engine::in_engine::Engine;
pub mod loopback {
    use crate::loopback::{bridge, copier, lazy, replicate, wire};
    pub(crate) use r_engine_engine::loopback::bridge::Bridge;
    pub(crate) use r_engine_engine::loopback::in_engine::Endpoint;
    pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
    pub mod remotes;
}
