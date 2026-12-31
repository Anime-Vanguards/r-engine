//! Random construction shared with the separate Studio VM.

use super::{luau_u32, new_random, random_number, seed_random};
use crate::{in_engine::Engine, lua::{Args, raise_at_caller, typeof_value, values}};
use crate::dispatch::lua::in_services::wrapped;
use crate::luau::prelude::*;
use std::rc::Rc;

/// Random.new: a seed's object, or without one the next of the run's unseeded sequence. Studio seeds from entropy; offline runs
/// stay deterministic, from the run's seed (the default seed 1 keeps the sequence it always had); the sequence's state is the
/// scheduler's, so a harness's Context.SetRandomSeed restarts it. The Studio VM (`studio`: lua/vms.rs) draws from a sequence of
/// its own, which starts as the game VM's does: its draws leave the game's sequence as it was.
#[doc(hidden)]
pub fn random_constructor(lua: &Lua, engine: &Rc<Engine>, studio: bool) -> LuaResult<LuaFunction> {
    let seeded = engine.clone();
    wrapped(lua, "new", move |lua, args| {
        let args = Args::new(args);
        let seed = match args.get(0) {
            LuaValue::Nil => {
                let mut state = seeded.state.borrow_mut();
                let run = state.sched.random_seed;
                let sequence = if studio { &mut state.sched.studio_unseeded_random } else { &mut state.sched.unseeded_random };
                let start = sequence.unwrap_or_else(|| luau_u32(0x9E3779B9u32 as f64 + (run - 1.0) * 2654435761.0) as f64);
                let next = start * 1103515245.0 + 12345.0;
                let next = luau_u32(next) as f64;
                *sequence = Some(next);
                next
            }
            // (measured likewise, Random-new-arguments: raised at the calling line, a vector named Vector3)
            other => match random_number(lua, other)? {
                Some(n) => n,
                None => return raise_at_caller(format!("invalid argument #1 to 'new' (number expected, got {})", typeof_value(&seeded, other))),
            },
        };
        let userdata = lua.create_userdata(crate::tags::RANDOM, new_random(&seeded, seed_random(seed)))?;
        Ok(values([LuaValue::UserData(userdata)]))
    })
}
