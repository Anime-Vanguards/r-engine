//! What the crate `motion` has of `loopback::replicate`, which itself is in `sync`

use super::*;

/// Runs `write`, then puts what it logged of `changes` in their order, after the rest it logged: each an instance's property, or
/// (None) its move. For writes the engine makes on the server in one order that a client hears in another
/// (world/physics/humanoid/seat.rs). Nothing logged before moves, so remote messages keep their places.
#[doc(hidden)]
pub fn in_order<T>(state: &mut State, changes: &[(InstanceId, Option<NameId>)], write: impl FnOnce(&mut State) -> T) -> T {
    let hold = state.loopback_log.as_mut().map(Log::hold);
    let done = write(state);
    if let (Some(hold), Some(log)) = (hold, state.loopback_log.as_mut()) {
        let recent = log.release(hold);
        for &(id, name) in changes {
            let found = recent.iter().position(|change| match change {
                Change::Prop(at, written, _) => *at == id && Some(*written) == name,
                Change::Moved { id: at, .. } => *at == id && name.is_none(),
                _ => false,
            });
            if let Some(found) = found {
                recent[found..].rotate_left(1);
            }
        }
    }
    done
}
