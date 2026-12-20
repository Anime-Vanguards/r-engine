//! What a parallel phase refuses for its thread safety, from Roblox's API reference: the Multithreading page's thread safety levels
//! (create.roblox.com/docs/scripting/multithreading#thread-safety: an Unsafe function "Cannot be called in parallel", an Unsafe
//! property "Cannot be read or written in parallel", a Read Parallel one "Can be read but not written", and "If an API member
//! doesn't specify a thread safety level, by default its thread safety level is Unsafe") and each member's level on its reference
//! page, which [`SAFE`] holds for the members marked Safe and [`UNSAFE_PROPERTIES`] for the properties marked Unsafe
//! (tools/thread-safety.mjs writes both; no event has a level).
//!
//! In the parallel part of a parallel phase (lua/actors.rs: after `task.desynchronize()`, a ConnectParallel handler, a
//! BindToMessageParallel binding), as a Studio 0.751 client refuses them (tools/parity/probes/studio_parallel_unsafe.luau,
//! parallel_yield_refused.luau and studio_parallel_unsafe_reads.luau), with no position and naming the class that declares the member:
//! - a call of any other method raises "Function Instance.Destroy is not safe to call in parallel", before its self and its
//!   arguments are looked at (`:` or through its value; Instance:FindFirstChild, BasePart:GetMass, ServiceProvider:FindService and
//!   WorldRoot:Raycast run, ServiceProvider:GetService is refused);
//! - a write of any other property, "Property BasePart.Transparency is not safe to write in parallel" (Name and Transparency are
//!   Read Parallel: their reads run);
//! - a read of a property marked Unsafe, "Property GuiBase2d.AbsoluteSize is not safe to read in parallel" (four of the 17 recorded);
//! - a read of an event, "Event Object.Changed is not safe to access in parallel".
//!
//! What the engine's own Luau does (services.luau carrying out a Safe method) is its own and runs. `Instance.new` runs.

use std::{ffi::CStr, rc::Rc};

use mlua::{Lua, ffi};

use super::{Flow, raise};
use crate::{ClassId, Engine, NameId};

/// The methods the reference marks Safe: the class that declares each and its name, sorted by the two
pub(crate) const SAFE: &[(&str, &str)] = include!("thread_safe_members.rs");

/// The properties the reference marks Unsafe ("Cannot be read or written in parallel"), as [`SAFE`]
pub(crate) const UNSAFE_PROPERTIES: &[(&str, &str)] = include!("thread_unsafe_properties.rs");

/// What a parallel part does with a member that is refused there
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Use {
    /// Calls a method
    Call,
    /// Writes a property
    Write,
    /// Reads a property
    Read,
    /// Reads an event
    Access,
}

/// The class that declares `class`'s member `name` (there or in a superclass), and the member's name
fn declared(engine: &Engine, class: ClassId, name: NameId) -> (&str, &str) {
    let reflection = &engine.reflection;
    (&*reflection.class(reflection.declaring_class(class, name)).name, reflection.name(name))
}

/// Whether the reference marks `class`'s member `name` Safe
pub(crate) fn is_safe(engine: &Engine, class: ClassId, name: NameId) -> bool {
    let (declaring, member) = declared(engine, class, name);
    SAFE.binary_search_by(|&(owner, safe)| (owner, safe).cmp(&(declaring, member))).is_ok()
}

/// Whether the reference marks `class`'s property `name` Unsafe, so that a parallel part may not read it
pub(crate) fn is_unreadable(engine: &Engine, class: ClassId, name: NameId) -> bool {
    UNSAFE_PROPERTIES.binary_search(&declared(engine, class, name)).is_ok()
}

/// What a parallel part's `use_` of `class`'s member `name` raises
pub(crate) fn message(engine: &Engine, use_: Use, class: ClassId, name: NameId) -> String {
    let (declaring, member) = declared(engine, class, name);
    match use_ {
        Use::Call => format!("Function {declaring}.{member} is not safe to call in parallel"),
        Use::Write => format!("Property {declaring}.{member} is not safe to write in parallel"),
        Use::Read => format!("Property {declaring}.{member} is not safe to read in parallel"),
        Use::Access => format!("Event {declaring}.{member} is not safe to access in parallel"),
    }
}

/// What a call of `class`'s method `name` raises in a parallel part; None for a Safe one
pub(crate) fn refusal(engine: &Engine, class: ClassId, name: NameId) -> Option<Rc<str>> {
    (!is_safe(engine, class, name)).then(|| Rc::from(message(engine, Use::Call, class, name)))
}

/// Raises `refusal` when the running thread is in a parallel phase's parallel part and a script's code made the call
#[inline]
pub(crate) fn check(lua: &Lua, engine: &Engine, refusal: &Option<Rc<str>>) -> Result<(), Flow> {
    // SAFETY: the running thread's state, valid while the callback runs
    if let Some(text) = refusal
        && engine.parallel_phases.get() > 0
        && super::actors::in_parallel(engine, lua.current_thread().to_pointer() as usize)
        && !unsafe { engine_frame(lua.state()) }
    {
        return raise(text.to_string());
    }
    Ok(())
}

/// Whether the innermost Luau frame of the thread `state` (C functions passed by) is the engine's own Luau, a chunk named
/// `r-engine.*` or `r-interface.*` (as lua/actors.rs caller_vm tells a script's frame)
///
/// # Safety
/// `state` is the running thread's state.
pub(crate) unsafe fn engine_frame(state: *mut ffi::lua_State) -> bool {
    unsafe {
        let mut debug: ffi::lua_Debug = std::mem::zeroed();
        let mut level = 0;
        while level < 128 && ffi::lua_getinfo(state, level, c"s".as_ptr(), &mut debug) != 0 {
            level += 1;
            if debug.source.is_null() {
                continue;
            }
            let source = CStr::from_ptr(debug.source).to_bytes();
            let chunk = source.strip_prefix(b"=").or_else(|| source.strip_prefix(b"@")).unwrap_or(source);
            if chunk == b"[C]" {
                continue;
            }
            return chunk.starts_with(b"r-engine.") || chunk.starts_with(b"r-interface.");
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table is sorted by its lookup's key and holds the reference's Safe members a parallel script leans on
    #[test]
    fn the_safe_members_are_sorted_and_hold_the_readers() {
        assert!(SAFE.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(UNSAFE_PROPERTIES.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(UNSAFE_PROPERTIES.contains(&("GuiBase2d", "AbsoluteSize")) && !UNSAFE_PROPERTIES.contains(&("GuiObject", "Size")));
        for method in [("Instance", "FindFirstChild"), ("Instance", "GetAttribute"), ("Object", "IsA"), ("WorldRoot", "Raycast"), ("Actor", "SendMessage"), ("Animator", "EvaluationThrottled")] {
            assert!(SAFE.contains(&method), "{method:?}");
        }
        for method in [("Instance", "Destroy"), ("Instance", "SetAttribute"), ("AssetService", "CreateEditableMeshAsync"), ("ServiceProvider", "GetService"), ("Instance", "Name"), ("Object", "Changed")] {
            assert!(!SAFE.contains(&method), "{method:?}");
        }
    }
}
