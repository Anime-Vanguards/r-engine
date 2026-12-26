//! What the crate `kinds` has of `services::reflection_data`, which itself is in `services`

use super::*;

/// Unassigned's bit: a requirement never needs it (Debris.MaxItems's Write permit names it and shows whatever the set holds)
#[doc(hidden)]
pub const UNASSIGNED: Caps = 1 << 8;

/// A game script's set (SecurityCapabilities.fromCurrent, the same on a client and a server): RunClientScript to
/// AvatarBehavior, every capability but the first five and the last four.
#[doc(hidden)]
pub const SCRIPT_CAPS: Caps = ((1 << 47) - 1) & !((1 << 5) - 1);

/// A plugin's set, what r-engine's edit run context holds: a game script's and Plugin and PluginOrOpenCloud. A plugin's code (Studio 0.748, edit
/// mode) is refused what needs RobloxScript, RobloxEngine or LocalUser (lua/capabilities.rs). The command bar's identity 4
/// holds LocalUser too: a playing client's identity-4 job reads DataCost and RobloxLocked, writes Lighting.LightingStyle, and is refused
/// what needs RobloxScript, RobloxEngine or InternalTest (Roblox 0.747, every property data/capability-properties.rs lists that the
/// job reaches); SecurityCapabilities.fromCurrent() prints a game script's set at identities 2, 4 and 8 alike.
#[doc(hidden)]
pub const PLUGIN_CAPS: Caps = SCRIPT_CAPS | 1 | (1 << 49);

/// The command bar's identity 4, what a harness run at `--identity 4` holds (Options::identity): a plugin's set and LocalUser.
/// Measured on Roblox 0.747, a playing client and a server: a job at identity 4 writes RunContext and Source
/// (PluginOrOpenCloud), makes a PluginAction (Plugin) and a DebuggerWatch (LocalUser), and is refused a Breakpoint (RobloxScript)
/// and a Player (WritePlayer): tools/parity/probes/identity_four.luau, player_new.luau.
#[doc(hidden)]
pub const IDENTITY_4_CAPS: Caps = PLUGIN_CAPS | (1 << 1);

/// The capability of `need` that `held` lacks, the first in [`CAPABILITY_ORDER`] when it lacks several (a client's error names one;
/// which of several is not measured: no permit a game script can reach needs two it lacks); None when it holds them all.
#[doc(hidden)]
pub fn first_lacking(held: Caps, need: Caps) -> Option<&'static str> {
    let missing = need & !(held | UNASSIGNED);
    (missing != 0).then(|| CAPABILITY_ORDER[missing.trailing_zeros() as usize])
}
