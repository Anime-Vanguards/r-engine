//! What the crate `lualib` has of `lua::instance::write_flags`, which itself is in `services`

use super::*;

pub const PRE_STORE: u16 = CFRAME | SIZE_PART | HUMANOID_HEALTH | TEXT_LOCALIZED | PLAYER_CHARACTER | SOUND_SCRIPT | ASSEMBLY_VELOCITY;
