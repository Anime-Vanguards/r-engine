//! VM-wide userdata allocation. Lune owns the low tags. Instance has its own
//! raw lifetime and destructor in raw.rs. Tags 128 and above are VM internals.

pub const INSTANCE_HANDLE: u8 = 33;
pub const ENUM_ITEM: u8 = 34;
pub const ENUM: u8 = 35;
pub const ENUMS: u8 = 36;
pub const FONT: u8 = 37;
pub const CONTENT: u8 = 38;
pub const TWEEN_INFO: u8 = 39;
pub const RANDOM: u8 = 40;
pub const DATE_TIME: u8 = 41;
pub const SIGNAL: u8 = 42;
pub const CONNECTION: u8 = 43;
pub const SHARED_TABLE: u8 = 44;
pub const USER: u8 = 45;
pub const SECRET: u8 = 46;
pub const FLOAT_CURVE_KEY: u8 = 47;
pub const ROTATION_CURVE_KEY: u8 = 48;
pub const COPIED: u8 = 49;
pub const DELIVERED: u8 = 50;
pub const RECEIPT: u8 = 51;
pub const PRELOAD_BATCH: u8 = 52;
pub const SHARED_LIBRARY: u8 = 53;
pub const PROVIDER_DOWNLOAD: u8 = 54;
