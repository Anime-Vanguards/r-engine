/// Its parts moved: the centres of mass go
pub const PLACE: u8 = 1;
/// Their mass changed: the masses and centres go
pub const MASS: u8 = 2;
/// Its assemblies' roots may change: the component goes
pub const ROOTS: u8 = 3;
/// Anchored: the component goes, kept aside for the write's price ([`super::reanchored`])
pub const ANCHORED: u8 = 4;
/// A joint's C0, C1, Attachment0 or Attachment1 changed: bumps `Joints::c01_version` to invalidate cached edge transforms
pub const C01: u8 = 5;
