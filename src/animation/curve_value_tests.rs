use glam::Quat;

use super::curve::{self, CUBIC, FloatKey, LINEAR, MarkerKey, RotationKey};

fn float_key(time: f32, value: f32) -> (f32, FloatKey) {
    (time, FloatKey { tick: curve::tick_of(time), value, mode: CUBIC, left: None, right: None })
}

/// A middle key's unset tangent where one segment's step is a hundredth of the other's: Studio returned 4.97512341
/// and 4.95049 at 0.5 s (the two values an earlier form of the rule had one float32 step off).
#[test]
fn an_unset_tangent_between_very_unequal_steps_is_studios() {
    for (last, time, studio) in [(10.1f32, 3.0f32, 4.975_123_4_f32), (10.2, 3.0, 4.950_49)] {
        let keys = curve::set(vec![float_key(0.0, 0.0), float_key(1.0, 10.0), float_key(time, last)]);
        let value = curve::float_at(&keys, 0.5).unwrap();
        assert_eq!(value.to_bits(), studio.to_bits(), "{value} against {studio}");
    }
}

fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len()).step_by(2).map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap()).collect()
}

/// `ValuesAndTimes` as Studio 0.747 wrote it (SerializationService:SerializeInstancesAsync of curves built by script).
#[test]
fn the_stored_form_reads_what_studio_wrote() {
    // FloatCurve: (0 s, 1, Cubic, right 0.25), (1 s, 2, Cubic, left 0.5), (2 s, 3, Cubic, left 0.75, right 1.25),
    // (3 s, 4, Linear, left 2.5)
    let floats = curve::decode_floats(&bytes(
        "020000000400000002020000803f0000803e0000803e0201000000400000003f0000003f0203000040400000403f0000a03f010100008040000020400000204001000000040000000000000060090000c0120000201c0000",
    ));
    let key = |tick, value, mode, left, right| FloatKey { tick, value, mode, left, right };
    assert_eq!(floats, vec![
        key(0, 1.0, CUBIC, None, Some(0.25)),
        key(2400, 2.0, CUBIC, Some(0.5), None),
        key(4800, 3.0, CUBIC, Some(0.75), Some(1.25)),
        key(7200, 4.0, LINEAR, Some(2.5), None),
    ]);
    assert_eq!(curve::decode_floats(&curve::encode_floats(&floats)), floats);
    assert_eq!(curve::decode_floats(&bytes("02000000000000000100000000000000")), vec![]);
    // RotationCurve: (0 s, 0.25 rad about Z, Cubic, tangents 0 and 0.5), (2 s, identity, Cubic, left 1.5),
    // (3 s, identity, Cubic, no tangent)
    let rotations = curve::decode_rotations(&bytes(
        "01000000030000000e00000000000000007955ff3daa007e3f000000000000003f060000000000000000000000000000803f0000c03f00000000020000000000000000000000000000803f0000000000000000010000000300000000000000c0120000201c0000",
    ));
    assert_eq!(rotations.iter().map(|key| (key.tick, key.mode, key.left, key.right)).collect::<Vec<_>>(), vec![
        (0, CUBIC, Some(0.0), Some(0.5)),
        (4800, CUBIC, Some(1.5), None),
        (7200, CUBIC, None, None),
    ]);
    assert!(rotations[0].rotation.angle_between(Quat::from_rotation_z(0.25)) < 1e-6);
    assert_eq!(curve::decode_rotations(&curve::encode_rotations(&rotations)), rotations);
    // MarkerCurve: "half" at 0.5 s, "a longer value" at 1 s, "" at 2 s
    let markers = curve::decode_markers(&bytes("020000000300000068616c660061206c6f6e6765722076616c756500000100000003000000b004000060090000c0120000"));
    let marker = |tick, value: &str| MarkerKey { tick, value: value.as_bytes().to_vec() };
    assert_eq!(markers, vec![marker(1200, "half"), marker(2400, "a longer value"), marker(4800, "")]);
    assert_eq!(curve::decode_markers(&curve::encode_markers(&markers)), markers);
    // Bytes that are not a curve hold no keys (and no count is trusted past the bytes there are)
    for junk in ["", "02", "0200000005000000", "02000000ffffffff01000000ffffffff"] {
        assert!(curve::decode_floats(&bytes(junk)).is_empty() && curve::decode_rotations(&bytes(junk)).is_empty() && curve::decode_markers(&bytes(junk)).is_empty());
    }
    let _: Vec<RotationKey> = rotations;
}
