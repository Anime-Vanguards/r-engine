//! What the crate `kinds` has of `player_scripts`, which itself is in `services`

use std::sync::Arc;

/// A script or folder of the defaults
#[derive(Debug)]
pub struct Node {
    pub name: Box<str>,
    pub class: &'static str,
    pub source: Option<Arc<[u8]>>,
    pub children: Vec<Node>,
}

/// What an install gives
#[derive(Debug, Default)]
pub struct Defaults {
    /// `PlayerModule`, `PlayerScriptsLoader`, `RbxCharacterSounds`, in [`NAMES`]' order (one the install lacks is left out)
    pub roots: Vec<Node>,
    /// The default `Animate`'s code for an R15 rig and an R6 one
    pub animate_r15: Option<Arc<[u8]>>,
    pub animate_r6: Option<Arc<[u8]>>,
}
