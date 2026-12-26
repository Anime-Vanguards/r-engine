//! What the crate `project` has of `lua::float_mode`, which itself is in `script`



/// Runs `f` in the default float mode, which keeps subnormal results: Rust that works out what a tool outside the engine made (a
/// data file's numbers as `rojo build` reads them, project/data_files.rs) gives that tool's answer when a script's call reaches it.
/// The caller's mode is put back after `f`, also when it panics.
pub fn default_mode<R>(f: impl FnOnce() -> R) -> R {
    in_mode(0, f)
}

/// Runs `f` with MXCSR's flush-to-zero and denormals-are-zero bits (0x8040) set to `bits`, the caller's put back after it
#[doc(hidden)]
pub fn in_mode<R>(bits: u32, f: impl FnOnce() -> R) -> R {
    #[cfg(target_arch = "x86_64")]
    {
        /// MXCSR's flush-to-zero and denormals-are-zero bits
        const FLUSHING: u32 = 0x8040;
        struct Restore(u32);
        impl Drop for Restore {
            fn drop(&mut self) {
                // SAFETY: puts back the mode register's value read below
                unsafe { std::arch::asm!("ldmxcsr [{}]", in(reg) &self.0, options(nostack, readonly, preserves_flags)) };
            }
        }
        let mut saved: u32 = 0;
        // SAFETY: stores the mode register into a local
        unsafe { std::arch::asm!("stmxcsr [{}]", in(reg) &mut saved, options(nostack, preserves_flags)) };
        if saved & FLUSHING != bits {
            let mode = (saved & !FLUSHING) | bits;
            let _restore = Restore(saved);
            // SAFETY: sets only the two bits the scripts' float mode is made of (Rust's code generation assumes them clear, and
            // a script's call already runs Rust with flush-to-zero on: the module's documentation)
            unsafe { std::arch::asm!("ldmxcsr [{}]", in(reg) &mode, options(nostack, readonly, preserves_flags)) };
            return f();
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = bits;
    f()
}
