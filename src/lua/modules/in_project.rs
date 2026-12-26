//! What the crate `project` has of `lua::modules`, which itself is in `script`



/// True during `r-engine run --batch`: files on disk stay constant for the batch, skipping redundant `stat()`
/// checks and duplicate precompile threads across parallel workers.
#[doc(hidden)]
pub static BATCH_FROZEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn is_batch_frozen() -> bool {
    BATCH_FROZEN.load(std::sync::atomic::Ordering::Relaxed)
}
