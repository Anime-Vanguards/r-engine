//! What the crate `kinds` has of `gui::path2d_layout`, which itself is in `gui`

use super::*;
use rustc_hash::FxHashMap;

/// Where the parents of paths were at the last frame's layout (or when first asked since).
#[derive(Default)]
pub struct Frames {
    #[doc(hidden)]
    pub parents: FxHashMap<InstanceId, Frame>,
}
