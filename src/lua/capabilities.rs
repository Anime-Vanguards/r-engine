//! The methods a game script may not call, for a capability it lacks ([`METHOD_CAPABILITIES`]).
//!
//! Measured in a playing client and its server at script identity 2 (Roblox 0.747, two sessions of each, and 0.748, one of each, all
//! alike): every method of data/reflection.json and data/reflection-security.json on every class a game script reaches, 2,392 of them on a
//! client and 2,380 on a server, read and called with nothing at all, which runs none of them
//! (tools/parity/probes/method_capabilities.luau).
//!
//! - A method reads as a function whatever it needs. A call raises "The current thread cannot call 'EnableCoverage' (lacking capability
//!   PluginOrOpenCloud)" exactly when its Call permit needs a capability the code lacks, 981 of them on a client, naming that one; every
//!   other one raises as a missing self does. The text has no position, and pcall catches it.
//! - The refusal comes before self and the arguments: with none, with any, on another instance or on none at all it is the same error, and
//!   whatever the side of the game would say (lua/sides.rs).
//! - Identity 4 (the command bar's, what a harness run at `--identity 4` has) holds Plugin, LocalUser and PluginOrOpenCloud: it calls the
//!   111 that need one of those (58, 40 and 13; one session of each side) and is refused the rest. A plugin's code (the edit run context) lacks LocalUser too (Studio 0.748, edit
//!   mode: the Workspace's and WorldRoot's).
//! - Fifteen of VoiceChatInternal's methods are called for all their permits say (tools/capability-properties.mjs CALLABLE).
//!
//! A host layer's behaviour for one takes its calls as they come, as the engine's own code would.

use crate::luau::Lua;

use super::{Flow, raise};
use crate::{ClassId, Engine, NameId, services::reflection_data};

#[doc(hidden)]
pub use r_engine_luacore::lua::capabilities::in_luacore;
#[doc(hidden)]
pub use in_luacore::{EMULATED, METHOD_CAPABILITIES};

/// What a call of a method needs that a game script lacks
#[doc(hidden)]
pub struct Permit {
    /// The class that declares the method
    #[doc(hidden)]
    pub declaring: ClassId,
    name: NameId,
    need: u64,
}

impl Permit {
    /// Raises what a client raises for a call by code that lacks the capability.
    #[doc(hidden)]
    pub fn check(&self, lua: &Lua, engine: &Engine) -> Result<(), Flow> {
        match reflection_data::first_lacking(engine.capabilities(lua), self.need) {
            Some(capability) => raise(format!("The current thread cannot call '{}' (lacking capability {capability})", engine.reflection.name(self.name))),
            None => Ok(()),
        }
    }
}

/// What a call of method `name` of `class`, declared there or in a superclass, needs that a game script lacks; None for a method scripts call
#[doc(hidden)]
pub fn permit(engine: &Engine, class: ClassId, name: NameId) -> Option<Permit> {
    let reflection = &engine.reflection;
    let declaring = reflection.declaring_class(class, name);
    let key = (&*reflection.class(declaring).name, reflection.name(name));
    let at = METHOD_CAPABILITIES.binary_search_by(|&(class, method, _)| (class, method).cmp(&key)).ok()?;
    Some(Permit { declaring, name, need: reflection_data::caps_of(METHOD_CAPABILITIES[at].2) })
}

/// Guards the engine's own behaviours for refused methods ([`EMULATED`]), before a host's layers, whose behaviours are called as they are.
#[doc(hidden)]
pub fn guard_emulated(engine: &Engine) {
    let mut behaviors = engine.behaviors.borrow_mut();
    for &(class, method) in EMULATED {
        if let (Some(class), Some(method)) = (engine.class_id(class), engine.reflection.name_id(method)) {
            behaviors.guard(class, method);
        }
    }
}
