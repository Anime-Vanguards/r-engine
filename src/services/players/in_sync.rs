//! The `services::players` operations compiled in `r-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// A server frame's network step (scheduler.rs heartbeat_timers, after a loopback run's receive point): a kicked player whose
/// connection closed in an earlier frame (or whose client left: [`leave_soon`]) leaves now, as the engine's own step that no script
/// pays for; a kick whose second has
/// passed closes its player's connection (a loopback run's client hears nothing the server sends from now on:
/// loopback::connection_closed). A kicked player that left meanwhile is forgotten. Nothing kicked: one compare.
pub(crate) fn network_step(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    close_connections(lua, engine)?;
    if !engine.options.edit_mode() {
        tell_idle(&mut engine.state.borrow_mut());
    }
    // (the characters the engine loads itself: a joined player's, a dead one's after RespawnTime)
    due_loads(lua, engine)?;
    // (the connections of the players that left: their ServerReplicators go after the leave's own events)
    let own_closed = super::super::starting::end_connections(&mut engine.state.borrow_mut(), &engine.reflection, &engine.hooks.borrow());
    // (and a client's own, which its Kick closed)
    if own_closed {
        super::super::starting::end_own_connection(lua, engine);
    }
    // (a client's character sounds, after what came in: world/character_sounds.rs)
    crate::session::world::character_sounds::network_step(lua, engine)?;
    // (and its own character's mood track: world/character_mood.rs)
    crate::session::world::character_mood::network_step(lua, engine)?;
    // (and a joined client's default AudioListener: world/default_listener.rs)
    crate::session::world::default_listener::network_step(engine);
    Ok(())
}

fn close_connections(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let (leaving, closing, own) = {
        let mut state = engine.state.borrow_mut();
        if state.collection.departures.kicks.is_empty() {
            return Ok(());
        }
        let Some(names) = state.collection.departures.names else { return Ok(()) };
        // (the frames' times are sums of their durations: a frame on the second's edge counts as not past it)
        let now = state.sched.now - 1e-6;
        let kicks = std::mem::take(&mut state.collection.departures.kicks);
        let (mut leaving, mut closing, mut kept, mut own) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for kick in kicks {
            let present = state.dom.get(kick.player).and_then(|instance| instance.parent).is_some_and(|parent| state.dom.at(parent).class == names.players);
            if !present {
                continue;
            }
            if kick.closed {
                leaving.push((kick.player, kick.kicked));
                if kick.own {
                    own.push(kick.player);
                }
            } else if now > kick.due {
                closing.push(kick.player);
                kept.push(Kick { closed: true, ..kick });
            } else if kick.frames > 0 {
                // (its client closed the connection itself: nothing to cut off here)
                kept.push(Kick { frames: kick.frames - 1, closed: kick.frames == 1, ..kick });
            } else {
                kept.push(kick);
            }
        }
        state.collection.departures.kicks = kept;
        (leaving, closing, own)
    };
    for player in closing {
        crate::session::loopback::connection_closed(lua, engine, player)?;
    }
    if !leaving.is_empty() {
        let muted = Muted::raise(&engine.state.borrow().sched.muted);
        for (player, kicked) in leaving {
            engine.state.borrow_mut().collection.departures.kicked = kicked.then_some(player);
            let _ = crate::session::lua::instance::set_parent(engine, player, None);
        }
        engine.state.borrow_mut().collection.departures.kicked = None;
        drop(muted);
    }
    // (the players whose own clients closed their connections: the calls waiting on them raise now)
    for player in own {
        crate::session::loopback::let_go(lua, engine, player)?;
    }
    Ok(())
}
