//! What the crate `kinds` has of `lua::globals`, which itself is in `lualib`



#[doc(hidden)]
pub static PRELUDE: &str = include_str!("../prelude.luau");
#[doc(hidden)]
pub static VECTOR3: &str = include_str!("../vector3.luau");

/// Whether any script set a memory category in this process (until then a new thread has nothing to take over)
#[doc(hidden)]
pub static MEMORY_CATEGORIES_SET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether any script set a memory category yet (coroutine.create's C function asks before calling into Rust)
#[doc(hidden)]
pub fn memory_categories_set() -> bool {
    MEMORY_CATEGORIES_SET.load(std::sync::atomic::Ordering::Relaxed)
}
