//! What the crate `motion` has of `loopback::replicate`, which itself is in `sync`

use super::*;

/// How much of the frame's log there is, for [`reorder`]
#[doc(hidden)]
pub fn logged(state: &State) -> usize {
    state.loopback_log.as_ref().map_or(0, Vec::len)
}

/// Puts what was logged since `mark` ([`logged`]) of `changes` in their order, after the rest logged since: each an instance's
/// property, or (None) its move. For writes the engine makes on the server in one order that a client hears in another
/// (world/physics/humanoid/seat.rs). Nothing logged before `mark` moves, so remote messages keep their places.
#[doc(hidden)]
pub fn reorder(state: &mut State, mark: usize, changes: &[(InstanceId, Option<NameId>)]) {
    let Some(log) = state.loopback_log.as_mut() else { return };
    for &(id, name) in changes {
        let found = log.iter().skip(mark).position(|change| match change {
            Change::Prop(at, written, _) => *at == id && Some(*written) == name,
            Change::Moved { id: at, .. } => *at == id && name.is_none(),
            _ => false,
        });
        if let Some(found) = found {
            let change = log.remove(mark + found);
            log.push(change);
        }
    }
}
