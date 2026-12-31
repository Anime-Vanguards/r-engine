//! What the crate `engine` has of `lua::types`, which itself is in `script`

use super::*;
use crate::dom::in_base::InstanceId;
use crate::luau::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::rc::Weak;

/// A script's Content. One that holds an Object keeps it alive while the value lives, as Roblox's does (measured in a
/// 0.747 client: an EditableImage only a Content holds stays usable after the collector ran; the Luau wrapper of the
/// object is collected and `Object` answers a new one): the object is pinned until the value is collected.
pub struct LContent(pub ContentValue, #[allow(dead_code)] #[doc(hidden)] pub ObjectPin);

impl LContent {
    /// A Content value of `lua`'s engine (an Object's is pinned while the value lives).
    pub fn new(lua: &Lua, content: ContentValue) -> Self {
        let pin = match &content {
            ContentValue::Object(id) => ObjectPin::new(lua, *id),
            _ => ObjectPin(None),
        };
        LContent(content, pin)
    }
}

/// Keeps a Content's object pinned while the Content value lives. A pin or unpin that finds the engine's state in use
/// (the collector of the Luau heap drops a value wherever it runs) waits in [`PENDING_PINS`] until the next instance
/// collection, which applies it before it looks for garbage.
pub struct ObjectPin(Option<(Weak<Engine>, InstanceId)>);

thread_local! {
    static PENDING_PINS: RefCell<Vec<(Weak<Engine>, InstanceId, bool)>> = const { RefCell::new(Vec::new()) };
}

impl ObjectPin {
    fn new(lua: &Lua, id: InstanceId) -> Self {
        let Some(engine) = lua.app_data_ref::<Rc<Engine>>().map(|engine| Rc::downgrade(&engine)) else { return ObjectPin(None) };
        pin(&engine, id, true);
        ObjectPin(Some((engine, id)))
    }
}

impl Drop for ObjectPin {
    fn drop(&mut self) {
        if let Some((engine, id)) = self.0.take() {
            pin(&engine, id, false);
        }
    }
}

fn pin(engine: &Weak<Engine>, id: InstanceId, on: bool) {
    let Some(strong) = engine.upgrade() else { return };
    match strong.state.try_borrow_mut() {
        Ok(mut state) if on => state.dom.pin(id),
        Ok(mut state) => state.dom.unpin(id),
        Err(_) => PENDING_PINS.with(|pending| pending.borrow_mut().push((engine.clone(), id, on))),
    }
}

/// Applies the Content pins and unpins that waited for `engine`'s state (lua::raw::collect, before it looks for garbage).
pub fn apply_pending_pins(engine: &Engine) {
    let mine: Vec<(InstanceId, bool)> = PENDING_PINS.with(|pending| {
        let mut pending = pending.borrow_mut();
        if pending.is_empty() {
            return Vec::new();
        }
        let mut mine = Vec::new();
        pending.retain(|(owner, id, on)| {
            if std::ptr::eq(owner.as_ptr(), engine) {
                mine.push((*id, *on));
                false
            } else {
                owner.strong_count() > 0
            }
        });
        mine
    });
    if mine.is_empty() {
        return;
    }
    let mut state = engine.state.borrow_mut();
    for (id, on) in mine {
        if on {
            state.dom.pin(id);
        } else {
            state.dom.unpin(id);
        }
    }
}

/// A standalone signal (Mouse events, BindableEvent.Event before an instance owns it).
pub fn new_signal(engine: &Engine, name: &str) -> SignalId {
    engine.state.borrow_mut().signals.create(Str::from(name))
}
