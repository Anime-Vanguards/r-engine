//! What the crate `project` has of `world::frame`, which itself is in `world`



/// How far a joint's C0 / C1 may be off orthonormal (an entry of RᵀR - I) before a write orthonormalizes it, with the same float32
/// Gram-Schmidt a part's CFrame gets past 1e-5 (world::frame::stored_rotation). Measured on a 0.747 playing client and server
/// (tools/parity/probes/joint_c0_tolerance.luau, captured twice on each side): kept with entries up to 4.8e-7 (a scale of 2.5e-7,
/// a column leaning 5e-7), orthonormalized from 5.07e-7 (a column leaning 5.5e-7); cframe_writes.luau's 27 C0 writes, their
/// residues of 1e-13 included, then match to the bit.
pub const JOINT_TOLERANCE: f32 = 5e-7;

/// A rotation (rows) as a client stores it in a part's CFrame: as written while every entry of RᵀR - I is within 1e-5 (a joint's
/// C0 / C1 within 5e-7: [`orthonormalized_within`], [`JOINT_TOLERANCE`]), else orthonormalized as `CFrame:Orthonormalize()` does it (lune_roblox's float32 Gram-Schmidt), and identity where
/// that is not a number (a zero column). Measured in a playing client (Studio 0.746, 2026-11-07): a column
/// stretched by 2e-6 or leaning 1e-5 toward another reads back as written, by 5e-6 or 2e-5 orthonormalized; a skewed
/// rotation reads back to the bit as Orthonormalize gives it, written to a part, through BulkMoveTo or as a Motor6D's C0; a
/// mirror stays one; a rotation with a zero column reads identity. (An Attachment's CFrame is stored otherwise:
/// [`attachment_stored`].)
pub fn stored_rotation(rows: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let normal = orthonormalized_within(rows, 1e-5);
    if normal.iter().flatten().all(|value| value.is_finite()) { normal } else { lune_roblox::datatypes::types::float32::IDENTITY }
}

/// A rotation as written while every entry of RᵀR - I is within `tolerance`, else as `CFrame:Orthonormalize()` makes it, not a
/// number and all: a joint's C0 / C1 keeps what a zero column or a column along another gives (lua/instance.rs stored_cframe),
/// where a part's CFrame takes the identity ([`stored_rotation`]).
pub fn orthonormalized_within(rows: [[f32; 3]; 3], tolerance: f32) -> [[f32; 3]; 3] {
    use lune_roblox::datatypes::types::float32;
    let column = |i: usize| [rows[0][i], rows[1][i], rows[2][i]];
    let (c0, c1, c2) = (column(0), column(1), column(2));
    let off = |a: [f32; 3], b: [f32; 3], want: f32| (float32::dot3(a, b) - want).abs() > tolerance;
    if !(off(c0, c0, 1.0) || off(c1, c1, 1.0) || off(c2, c2, 1.0) || off(c0, c1, 0.0) || off(c0, c2, 0.0) || off(c1, c2, 0.0)) {
        return rows;
    }
    float32::orthonormalize(&rows)
}
