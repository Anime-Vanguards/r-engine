//! The `world::default_listener` operations compiled in `r-engine-engine`.

use super::*;
use crate::scene::in_engine::State;

/// A client joined its server (lua/globals.rs join_local_player): its next network step looks at the place's property
#[doc(hidden)]
pub fn joined(state: &mut State) {
    state.default_listener.joined = true;
}

/// The local player's Character with its PrimaryPart, when it has both
#[doc(hidden)]
pub fn character_of(engine: &Engine, state: &State) -> Option<(InstanceId, InstanceId)> {
    let held = |id: InstanceId, name: &str| {
        let value = state.dom.raw_get(id, engine.reflection.name_id(name)?).and_then(Value::as_instance)?;
        state.dom.get(value).map(|_| value)
    };
    let character = held(engine.world().local_player?, "Character")?;
    Some((character, held(character, "PrimaryPart")?))
}
