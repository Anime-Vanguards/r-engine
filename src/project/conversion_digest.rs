//! A leaf of its own so a change to the digest only dirties one small codegen unit. Snapshots and
//! optional model bundles share the same conversion rules.

const DIGEST: &str = include!(concat!(env!("OUT_DIR"), "/conversion_digest.rs"));

#[inline(never)]
#[doc(hidden)]
pub fn get() -> &'static str {
    std::hint::black_box(DIGEST)
}
