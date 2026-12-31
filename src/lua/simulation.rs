//! RunService step bindings, including in an ordinary place. Creator Hub, Server authority, "Simulation access"
//! and "Instance stitching", and a 0.751 client and server run by our automation tool: both bindings allow
//! property reads and Safe methods too. A method is checked at lookup and again when called through a saved value.

use std::cell::Cell;

use crate::luau::{Lua, ffi};

use super::{Flow, raise, thread_safety};
use crate::instance::{Member, WriteGate};
use crate::runtime::{ClassId, Engine, InstanceId, NameId};

const MEMBERS: &[(&str, &str)] = include!("simulation_members.rs");

/// Scope the restriction to one resume, including nested synchronous work (even task.spawn and coroutine.wrap).
/// The binding may yield, fail or return a thread for reuse. Deferred work already runs outside this scope.
pub(crate) fn enter(engine: &Engine) -> impl Drop + '_ {
    struct Scope<'a>(&'a Cell<bool>, bool);
    impl Drop for Scope<'_> {
        fn drop(&mut self) {
            self.0.set(self.1);
        }
    }
    Scope(&engine.simulation_callback, engine.simulation_callback.replace(true))
}

pub enum Access {
    Event,
    Method,
    Write(InstanceId),
}

/// # Safety
/// `state` is the running thread's state.
#[inline]
pub unsafe fn refusal(state: *mut ffi::lua_State, engine: &Engine, class: ClassId, name: NameId, access: Access) -> Option<String> {
    if !engine.simulation_callback.get() {
        return None;
    }
    let key @ (owner, member) = thread_safety::declared(engine, class, name);
    if MEMBERS.binary_search(&key).is_ok() {
        return None;
    }
    let (label, suffix) = match access {
        Access::Method if thread_safety::is_safe(engine, class, name) => return None,
        Access::Method => ("Function", ""),
        Access::Event => ("Event", ""),
        Access::Write(id) => match engine.resolve_member(class, name) {
            Member::Callback => ("Callback", ""),
            Member::Property { write: WriteGate::Open | WriteGate::Granted, .. }
                if crate::services::in_data_model(&engine.state.borrow(), id) => ("Writing to", " on Instances in the DataModel"),
            _ => return None,
        },
    };
    // A behaviour implemented in the engine's own Luau may use other members internally.
    if unsafe { thread_safety::engine_frame(state) } {
        return None;
    }
    Some(format!("{label} {owner}.{member} is not allowed for simulation callbacks{suffix}"))
}

#[inline]
pub(crate) fn check_method(lua: &Lua, engine: &Engine, class: ClassId, name: NameId) -> Result<(), Flow> {
    // SAFETY: this method is called by the running thread.
    if let Some(message) = unsafe { refusal(lua.state(), engine, class, name, Access::Method) } {
        return raise(message);
    }
    Ok(())
}
