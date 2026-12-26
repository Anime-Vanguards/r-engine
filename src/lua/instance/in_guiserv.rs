//! What the crate `guiserv` has of `lua::instance`, which itself is in `lualib`

use super::*;
use crate::scheduler::JobTarget;
use mlua::prelude::*;

/// What a Sound's or a SoundGroup's Volume write of `number` stores ([`write_flags::VOLUME`]), on every write path (this slow
/// entry and `raw.rs` `Write::Volume`): world::sound::volume_as_stored's hold to 0..10, NaN keeping the value, and a -0 kept as
/// a 0.747 client and server keep it (parity probe sound_group_volume). The -0 is found by its bits, so no float folding can
/// store +0: Rust 1.90's LLVM compiles the hold's `x < 0 ? 0 : x` on a widened float32 (the fast path) as `x <= 0 ? 0 : x`.
#[inline]
#[doc(hidden)]
pub fn volume_for(engine: &Engine, id: InstanceId, name: NameId, number: &mut f64) {
    if number.to_bits() != (-0.0f64).to_bits() {
        crate::world::sound::volume_as_stored(engine, id, name, number);
    }
}

/// A deferred resumption of `thread` with `args` (task.defer, module waiters).
pub fn defer_thread(engine: &Engine, thread: LuaThread, args: Vec<Value>) {
    engine.state.borrow_mut().sched.defer(JobTarget::Thread(thread), args);
}
