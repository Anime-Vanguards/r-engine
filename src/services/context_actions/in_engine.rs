//! What the crate `engine` has of `services::context_actions`, which itself is in `guiserv`

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// The bound actions ([`State::context_actions`])
#[derive(Default)]
pub struct Actions {
    /// By priority, the lowest first; among equal ones in the order they were bound (the last is the top)
    #[doc(hidden)]
    pub bound: Vec<Binding>,
    #[doc(hidden)]
    pub touch: Option<Rc<dyn TouchButtons>>,
    /// The local player's last character ([`tool_moved`])
    #[doc(hidden)]
    pub watched: Option<InstanceId>,
    /// The Tool MouseButton1 activates ([`deliver`]): the last that came into the local player's character, until a Tool leaves it
    /// ([`tool_moved`]) or Character is written ([`character_set`])
    #[doc(hidden)]
    pub tool: Option<InstanceId>,
    /// BindActivate's keys, a list for each UserInputType, in the order they were bound ([`activations`])
    #[doc(hidden)]
    pub activators: Vec<(EnumItemId, Vec<EnumItemId>)>,
    /// Interned reflection ids installed by [`install`]
    #[doc(hidden)]
    pub names: Option<Rc<Names>>,
}

/// A host's touch buttons: what a touch client's ContextActionTouch core script shows for the actions bound with createTouchButton.
/// The core calls it inside the script's call, with no engine borrow held; a button's touches call the action through [`call`].
pub trait TouchButtons {
    /// `action` was bound, and asked for a button
    fn bound(&self, lua: &Lua, engine: &Rc<Engine>, action: &LuaString) -> LuaResult<()>;
    /// `action` was unbound, by UnbindAction or a bind of its name (its handler's Cancel came before), whether it has a button or not
    fn unbound(&self, lua: &Lua, engine: &Rc<Engine>, action: &LuaString) -> LuaResult<()>;
    /// UnbindAllActions
    fn cleared(&self, lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()>;
    /// SetTitle, SetImage or SetPosition (`what`: "Title", "Image", "Position") of a bound action, its value cast (a string, a UDim2)
    fn set(&self, lua: &Lua, engine: &Rc<Engine>, action: &LuaString, what: &'static str, value: LuaValue) -> LuaResult<()>;
    /// GetButton of a bound action: its button, or nil
    fn button(&self, lua: &Lua, engine: &Rc<Engine>, action: &LuaString) -> LuaResult<LuaValue>;
}
