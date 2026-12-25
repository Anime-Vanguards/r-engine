//! What the crate `base` has of `lua::modules::store`, which itself is in `kinds`


/// SHA-256 digest of `bytes`. Uses `sha2` when feature `bundles` is enabled and EncodingService's own
/// (services/encoding/digest.rs) otherwise, keeping zero extra dependencies.
#[cfg(feature = "bundles")]
#[doc(hidden)]
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

#[cfg(not(feature = "bundles"))]
#[doc(hidden)]
pub use crate::services::encoding::digest::sha256;
