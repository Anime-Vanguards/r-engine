//! The `services::players` operations compiled in `r-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// A player a play run's harness lets in (Context.Join, record/run.rs): a new Player named and identified as `profile` gives
/// (lua/globals.rs set_identity), its answers from `profile` unless it is the run's own player, whose are the run's (lua/stubs.rs
/// add_joined_profile), entering Players as any joining player does (services/mod.rs: on a server its StarterGear, Backpack and
/// PlayerGui and its team, then PlayerAdded, then ChildAdded) in the engine's own step, which no script pays for. Another player's
/// profile that sets no identity.userId gets the lowest id from 1 up that no player in the game has, nor the run's own player, nor
/// a loopback client's. A user in the game already is refused: a user is in a game once. So is a loopback client's user while its
/// client is connected (joined or waiting to); once that client left or was cut off, its user may join again under the same
/// UserId, as a player with no client (Roblox lets a user who left join the same server again).
#[doc(hidden)]
pub fn join(lua: &Lua, engine: &Rc<Engine>, mut profile: Rc<crate::rigs::client_profile::ClientProfile>, own: bool) -> Result<InstanceId, String> {
    let players = crate::rigs::services::get_service(engine, engine.world().game, "Players").map_err(|_| "the run has no Players".to_string())?;
    let class = engine.reflection.class_id("Player").ok_or("no Player class")?;
    {
        let state = engine.state.borrow();
        let ids: Vec<(f64, InstanceId)> = state.dom.at(players).children.iter().filter(|&&child| state.dom.at(child).class == class).filter_map(|&child| Some((state.dom.number(child, K::UserId as NameId)?, child))).collect();
        // (a loopback server's clients' users, each with whether its client is connected: joined or waiting to, not left nor cut off)
        let clients: Vec<(f64, bool)> = engine.loopback().map_or_else(Vec::new, |endpoint| {
            endpoint
                .links
                .borrow()
                .iter()
                .filter_map(|link| {
                    let (player, _) = link.player.get()?;
                    let connected = !link.left.get() && !link.cut.get();
                    Some((state.dom.number(player, K::UserId as NameId)?, connected))
                })
                .collect()
        });
        if !own && profile.identity.user_id.is_none() {
            let taken = |id: f64| id == engine.profile().identity.user_id() || ids.iter().any(|&(held, _)| held == id) || clients.iter().any(|&(client, _)| client == id);
            let free = (1..).map(f64::from).find(|&id| !taken(id)).unwrap_or(1.0);
            Rc::make_mut(&mut profile).identity.user_id = Some(free);
        }
        let user_id = profile.identity.user_id();
        if let Some(&(_, present)) = ids.iter().find(|&&(held, _)| held == user_id) {
            let name = String::from_utf8_lossy(state.dom.at(present).name.as_bytes()).into_owned();
            return Err(format!("user {user_id} is in the game already ({name}): give the player an identity.userId of its own"));
        }
        if !own && clients.contains(&(user_id, true)) {
            // (a run given a client profile, --client-profile or its environment variable: a source besides the device shorthands
            // launch.rs client_profiles records)
            let profiled = engine.profile().sources.iter().any(|source| source != "R_ENGINE_DEVICE" && source != "--device");
            let whose = if profiled { "a client of the run (--client-profile)" } else { "the run's loopback client" };
            return Err(format!("user {user_id} is {whose}: give the player an identity.userId of its own"));
        }
    }
    let player = {
        let mut state = engine.state.borrow_mut();
        let player = core::create_named(&mut state, &engine.reflection, class, profile.identity.name());
        crate::rigs::lua::globals::set_identity(&mut state, &engine.reflection, player, &profile);
        player
    };
    if !own {
        crate::rigs::lua::stubs::add_joined_profile(lua, engine, profile).map_err(|error| error.to_string())?;
    }
    let muted = Muted::raise(&engine.state.borrow().sched.muted);
    let joined = crate::rigs::lua::instance::set_parent(engine, player, Some(players));
    drop(muted);
    joined.map_err(|_| "the player cannot join".to_string())?;
    Ok(player)
}
