use super::arc_cosine;

/// Results of the Windows C runtime's `acosf`, as bits: the first nine are inputs where rounding from double gives another one.
#[test]
fn the_c_runtimes_digits() {
    for (input, result) in [
        (0xbf7f_009au32, 0x4043_68eeu32),
        (0xbf56_84a0, 0x4024_1e08),
        (0xbf43_b88c, 0x401c_3b3c),
        (0xbf31_8999, 0x4015_93b4),
        (0xbf1f_81ee, 0x400f_94f3),
        (0xbf0e_ceb5, 0x400a_67b2),
        (0xbec0_eeeb, 0x3ffa_8439),
        (0x3f20_d660, 0x3f64_3734),
        (0x3f7a_384d, 0x3e5a_0350),
        (1.0f32.to_bits(), 0x0000_0000),
        ((-1.0f32).to_bits(), 0x4049_0fdb),
        (0.0f32.to_bits(), 0x3fc9_0fdb),
        (0.5f32.to_bits(), 0x3f86_0a92),
        ((-0.5f32).to_bits(), 0x4006_0a92),
        (1e-9f32.to_bits(), 0x3fc9_0fdb),
    ] {
        assert_eq!(arc_cosine(f32::from_bits(input)).to_bits(), result, "acos of {}", f32::from_bits(input));
    }
}
