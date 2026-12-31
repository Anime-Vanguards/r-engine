//! A server's SpawnLocations with AllowTeamChangeOnTouch: each gets one listener of the engine's own the first frame it has the
//! property (services.luau `R.WatchSpawn`, which says what a touch does), with physics on, as nothing touches without it.

use std::{cell::RefCell, collections::HashSet, rc::Rc};

use crate::luau::prelude::*;

use crate::dispatch::{
    Engine, InstanceId,
    lua::{instance_value, stubs},
    scheduler::{IdleHook, Muted, Phase},
};

#[doc(hidden)]
pub fn install(engine: &Rc<Engine>) {
    if !engine.options.server() || !engine.options.physics {
        return;
    }
    let (Some(class), Some(allow)) = (engine.reflection.class_id("SpawnLocation"), engine.reflection.name_id("AllowTeamChangeOnTouch")) else { return };
    engine.state.borrow_mut().dom.count_of_class(class);
    let watched: RefCell<HashSet<InstanceId>> = RefCell::default();
    let idle = IdleHook { idle: Rc::new(move |engine| engine.state.borrow().dom.tracked_count(class) == 0), skipped: None };
    engine.state.borrow_mut().sched.add_idle_hook(Phase::Heartbeat, Rc::new(move |lua, engine, _| {
        let found: Vec<InstanceId> = {
            let state = engine.state.borrow();
            let Some(slots) = state.dom.tracked_slots(class) else { return Ok(()) };
            let mut watched = watched.borrow_mut();
            slots.iter().filter_map(|&slot| state.dom.id_at_slot(slot)).filter(|&id| state.dom.boolean(id, allow) == Some(true) && watched.insert(id)).collect()
        };
        if found.is_empty() {
            return Ok(());
        }
        let _muted = Muted::raise(&engine.state.borrow().sched.muted);
        let watch: LuaFunction = lua.named()?.raw_read::<LuaTable>(stubs::STUBS)?.raw_read("WatchSpawn")?;
        for spawn in found {
            watch.call_void(&[instance_value(lua, engine, spawn)?])?;
        }
        Ok(())
    }), idle);
}
