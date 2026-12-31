//! What the crate `physics` has of `world::parts`, which itself is in `world`

use super::*;
use crate::luau::prelude::*;

/// An Instance argument: nil is None; a value that is no instance raises "Unable to cast value to Object".
#[doc(hidden)]
pub fn object_argument(args: &Args, at: usize) -> Result<Option<InstanceId>, Flow> {
    match args.get(at) {
        LuaValue::Nil => Ok(None),
        _ => match args.instance(at) {
            Some(id) => Ok(Some(id)),
            None => raise("Unable to cast value to Object"),
        },
    }
}
