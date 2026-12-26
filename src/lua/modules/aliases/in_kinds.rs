//! What the crate `kinds` has of `lua::modules::aliases`, which itself is in `script`

use std::collections::BTreeMap;

/// The aliases a `.config` defines: lower-case name (ASCII only) -> the path it stands for, cut at a NUL as a C string is
#[derive(Default)]
#[doc(hidden)]
pub struct AliasTable {
    #[doc(hidden)]
    pub names: BTreeMap<String, String>,
}
