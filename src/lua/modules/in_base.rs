//! What the crate `base` has of `lua::modules`, which itself is in `script`



/// The process runs many VMs one after another and keeps what their mounts read ([`reuse_compiled_modules`])
#[doc(hidden)]
pub static KEEPING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether this process keeps mounts' listings, stamps and plans between runs (a service: [`reuse_compiled_modules`])
pub fn keeping_between_runs() -> bool {
    KEEPING.load(std::sync::atomic::Ordering::Relaxed)
}
