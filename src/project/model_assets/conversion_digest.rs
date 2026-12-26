const DIGEST: &str = include!(concat!(env!("OUT_DIR"), "/conversion_digest.rs"));

#[inline(never)]
#[doc(hidden)]
pub fn get() -> &'static str {
    std::hint::black_box(DIGEST)
}
