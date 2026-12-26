//! What the crate `kinds` has of `lua::vms`, which itself is in `script`



/// The VM code runs in, within its DataModel
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Vm {
    /// The game's scripts and the modules they require; a harness at identity 2 (r-engine's default) and an edit run's
    #[default]
    Game,
    /// Studio's own code: a play run's harness at `--identity 4` (the command bar's), what it makes and the modules it requires
    Studio,
    /// An Actor's scripts and the modules they require, by the Actor's key ([`vm_key`])
    Actor(u64),
}
