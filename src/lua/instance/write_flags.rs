
pub const CFRAME: u16 = 1 << 0;
pub const SIZE_PART: u16 = 1 << 1;
/// A Humanoid's Health or MaxHealth (held to its range before the store), or its WalkToPoint (a write of the point it holds
/// still starts a walk)
pub const HUMANOID_HEALTH: u16 = 1 << 2;
pub const TEXT_LOCALIZED: u16 = 1 << 3;
pub const PLAYER_CHARACTER: u16 = 1 << 4;
pub const SOUND_SCRIPT: u16 = 1 << 5;
pub const SOUND_PRICED: u16 = 1 << 6;
pub const IS_PART: u16 = 1 << 7;
pub const IS_CAMERA: u16 = 1 << 8;
pub const GEOMETRY: u16 = 1 << 9;
pub const TOGGLE: u16 = 1 << 10;
/// The price moves with whether the instance is in the DataModel (cost.rs write_by_place: `price[1]` in it, `price[0]` out)
pub const IN_DATA_MODEL: u16 = 1 << 11;
pub const SERVER_REPLICATED: u16 = 1 << 12;
/// A GUI object's: the price moves with a layer collector above it too (`price[2]` and `price[3]`)
pub const UNDER_LAYER: u16 = 1 << 13;
/// A Sound's or a SoundGroup's Volume: held to 0..10 before the store ([`volume_for`](super::volume_for); handled inline by
/// `raw.rs` `Write::Volume` and the slow `script_set_property` entry so `script_set_property_planned` skips `PRE_STORE`)
pub const VOLUME: u16 = 1 << 14;
/// A property whose writes reach clients only while the instance is in a world (a part's velocities, loopback/replicate.rs
/// WITH_THE_WHOLE), so replicating one is paid for only there
pub const REPLICATED_IN_WORLD: u16 = 1 << 15;
