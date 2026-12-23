use super::{cosine, sine};

/// Results of the Windows C runtime's `sinf`, as bits: the first eight are angles where rounding from double gives another one.
#[test]
fn the_c_runtimes_sine() {
    for (angle, result) in [
        (0x3f3a_7247u32, 0x3f2a_6531u32),
        (0x3f55_6e45u32, 0x3f3d_8cfeu32),
        (0x4018_4b42u32, 0x3f30_bc0au32),
        (0x4077_c1e3u32, 0xbf2a_a53au32),
        (0x40b2_ca9cu32, 0xbf24_203du32),
        (0xc01f_d891u32, 0xbf19_b3bau32),
        (0x4307_d1a9u32, 0xbf2a_d06du32),
        (0x4017_288cu32, 0x3f33_fe24u32),
        (0x0000_0000u32, 0x0000_0000u32),
        (0x3ba3_d70au32, 0x3ba3_d6ddu32),
        (0xbbff_9724u32, 0xbbff_967au32),
        (0x3f49_0fdbu32, 0x3f35_04f3u32),
        (0x4049_0fdbu32, 0xb3bb_bd2eu32),
        (0x3586_37bdu32, 0x3586_37bdu32),
    ] {
        assert_eq!(sine(f32::from_bits(angle)).to_bits(), result, "sin of {}", f32::from_bits(angle));
    }
}

/// The same for `cosf`.
#[test]
fn the_c_runtimes_cosine() {
    for (angle, result) in [
        (0x3f3d_bf63u32, 0x3f3c_d724u32),
        (0x3f5d_1971u32, 0x3f26_4f9cu32),
        (0x400a_a511u32, 0xbf0f_9a2fu32),
        (0x407c_cd25u32, 0xbf30_cd84u32),
        (0x40af_9663u32, 0x3f33_136du32),
        (0xbf41_80fdu32, 0x3f3a_48b6u32),
        (0x4356_7a07u32, 0x3f29_44e9u32),
        (0x4017_288cu32, 0xbf36_0a47u32),
        (0x0000_0000u32, 0x3f80_0000u32),
        (0x3ba3_d70au32, 0x3f7f_ff2eu32),
        (0xbbff_9724u32, 0x3f7f_fe02u32),
        (0x3f49_0fdbu32, 0x3f35_04f3u32),
        (0x4049_0fdbu32, 0xbf80_0000u32),
        (0x3586_37bdu32, 0x3f80_0000u32),
    ] {
        assert_eq!(cosine(f32::from_bits(angle)).to_bits(), result, "cos of {}", f32::from_bits(angle));
    }
}
