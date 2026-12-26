//! What the crate `luacore` has of `lua::vms`, which itself is in `script`



/// Owner tag bit: the thread runs at the run's harness identity (`--identity 4`: the command bar's; 5: a plugin's), whatever its
/// VM. No script's run has it, so such threads never stop with a script (scripts.rs)
pub const HARNESS: u32 = 1 << 31;
/// Owner tag bit: the thread runs in its DataModel's Studio VM
pub const STUDIO: u32 = 1 << 30;
/// The owner tag's context bits; the rest is the script run's tag (scripts.rs keeps its tags below [`STUDIO`])
pub const CONTEXT: u32 = HARNESS | STUDIO;
