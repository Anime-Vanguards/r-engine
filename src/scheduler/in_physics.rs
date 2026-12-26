//! What the crate `physics` has of `scheduler`, which itself is in `engine`

use super::*;

/// A resumption point of the script timeout's (watchdog.rs [`crate::watchdog::point`]) while this lives: a flush of the deferred
/// queue, an engine event's handlers with the flush after them. What joints moved is placed when a server's opens, but not when one
/// opens inside another (world/joints/unread.rs).
#[doc(hidden)]
pub fn resumption_point(engine: &Engine) -> ResumptionPoint {
    if engine.state.borrow().sched.open_points.get() == 0 {
        crate::world::joints::unread::point_opens(engine);
    }
    quiet_point(engine)
}
