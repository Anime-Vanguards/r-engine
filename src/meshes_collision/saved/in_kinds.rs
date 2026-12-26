//! What the crate `kinds` has of `meshes_collision::saved`, which itself is in `physics`

use glam::Vec3;
use std::io::Read;

#[doc(hidden)]
pub fn fidelity(bytes: &[u8]) -> Option<&'static str> {
    let header = bytes.strip_prefix(b"CSGPHS")?;
    match (word(header, 0)?, header.get(4..)?) {
        (0, b"BLOCK") => Some("Box"),
        (8, [1, 0, ..]) => Some("Hull"),
        // The two-block UnionOperation saved at Default in 0.747 uses code 6.
        (8, [2 | 6, 0, ..]) => Some("Default"),
        (8, [3, 0, ..]) => Some("PreciseConvexDecomposition"),
        (8, [7, _, ..]) => Some("Tunable"),
        _ => None,
    }
}

#[doc(hidden)]
pub fn word(bytes: &[u8], index: usize) -> Option<u32> {
    let start = index.checked_mul(4)?;
    Some(u32::from_le_bytes(bytes.get(start..start.checked_add(4)?)?.try_into().ok()?))
}

#[doc(hidden)]
pub fn point(bytes: &[u8]) -> Option<Vec3> {
    let p = Vec3::new(f32::from_bits(word(bytes, 0)?), f32::from_bits(word(bytes, 1)?), f32::from_bits(word(bytes, 2)?));
    p.is_finite().then_some(p)
}

/// The first 60 decompressed bytes contain the unscaled bounds, before any connectivity or vertices.
#[doc(hidden)]
pub fn bounds(bytes: &[u8]) -> Option<(Vec3, Vec3)> {
    let header = bytes.strip_prefix(b"CSGPHS")?;
    if word(header, 0)? != 8 { return None; }
    let mut decoder = zstd::stream::read::Decoder::new(header.get(6..)?).ok()?;
    let mut info = [0; 60];
    decoder.read_exact(&mut info).ok()?;
    let min = point(&info[36..48])?;
    let max = point(&info[48..])?;
    min.cmple(max).all().then_some((min, max))
}
