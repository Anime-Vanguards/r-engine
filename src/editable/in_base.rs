//! What the crate `kinds` has of `editable`, which itself is in `engine`

use super::*;
use crate::in_base::Options;
use crate::in_base::RunContext;
use rustc_hash::FxHashMap;

#[doc(hidden)]
pub const PIXEL_BYTES: u64 = 4;

#[doc(hidden)]
pub struct Budget {
    #[doc(hidden)]
    pub remaining: u64,
    #[doc(hidden)]
    pub charges: FxHashMap<InstanceId, u64>,
}

impl Budget {
    pub fn new(options: &Options) -> Option<Box<Self>> {
        if options.edit_mode() || options.run_context != RunContext::Client {
            return None;
        }
        let remaining = options.profile.device.editable_memory_bytes?;
        Some(Box::new(Self { remaining, charges: FxHashMap::default() }))
    }
}
