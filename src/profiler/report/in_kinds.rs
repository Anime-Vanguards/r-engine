//! What the crate `kinds` has of `profiler::report`, which itself is in `top`



/// The environment variable a tool of r-engine's own sets for the runs it makes (`r-engine profile try`: its harness is r-engine's, not the
/// user's): the harness's code is then r-engine's tool code too
pub const TOOL_HARNESS_ENV: &str = "R_ENGINE_PROFILE_TOOL_HARNESS";

#[doc(hidden)]
#[doc(hidden)]
pub static TOOL_HARNESS_ENV_LOCK: std::sync::RwLock<()> = std::sync::RwLock::new(());

thread_local! {
    #[doc(hidden)]
    pub static TOOL_HARNESS_WRITE_HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Reads [`TOOL_HARNESS_ENV`] without racing tests that temporarily set it.
#[doc(hidden)]
pub fn tool_harness_enabled() -> bool {
    let _guard = (crate::testing::on() && !TOOL_HARNESS_WRITE_HELD.with(std::cell::Cell::get)).then(|| TOOL_HARNESS_ENV_LOCK.read().unwrap_or_else(|poisoned| poisoned.into_inner()));
    std::env::var_os(TOOL_HARNESS_ENV).is_some_and(|value| value == "1")
}
