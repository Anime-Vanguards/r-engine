//! What the crate `engine` has of `world::parts`, which itself is in `world`

use super::*;

#[doc(hidden)]
pub fn no_collision_ends(state: &State, reflection: &Reflection, constraint: InstanceId) -> Option<(InstanceId, [Option<InstanceId>; 2])> {
    if state.dom.boolean(constraint, reflection.name_id("Enabled")?) == Some(false) { return None; }
    let world = joints::world_root(state, reflection, constraint)?;
    let end = |name| state.dom.raw_get(constraint, name).and_then(Value::as_instance);
    Some((world, [end(reflection.name_id("Part0")?), end(reflection.name_id("Part1")?)]))
}
