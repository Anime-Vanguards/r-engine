use super::*;
use serde::Serialize;

/// Verifies that `SoundRowWriter` produces bytes identical to `compact_line(&SoundRowSer)` across every
/// event variant, region combination, spatial/null emitter, roll-off mode, escaped string, special float, and
/// cache hit/miss transition.
#[test]
fn sound_row_writer_matches_serde_json_byte_for_byte() {
    let mut inner = Inner::default();
    let s_plain = inner.sound_strings.intern("Workspace.Speaker.Tone");
    let s_escaped = inner.sound_strings.intern("Workspace.\"Quote\"\\Slash\nLine\tTab\x01End");
    let s_id = inner.sound_strings.intern("rbxassetid://9100000101");
    let s_part = inner.sound_strings.intern("Workspace.Part\"1\"\\A");
    let s_att = inner.sound_strings.intern("Workspace.Post.Bell");
    let r0 = inner.push_region(Some((0.1, 0.4)));
    let r1 = inner.push_region(Some((0.2, 0.33)));
    let ro_part = inner.intern_roll_off(RollOff { mode: "Linear", min: 4.0, max: 40.0, scale: 1.0, doppler: 1.0, factor: 3.33 });
    let ro_att = inner.intern_roll_off(RollOff { mode: "InverseTapered", min: 10.0, max: 10000.0, scale: 0.5, doppler: 2.0, factor: 10.0 });
    let p_null = inner.sound_places.len() as u32;
    inner.sound_places.push(RowPlace { position: [0.0; 3], path: 0, roll_off: NO_INDEX, kind: EmitterKind::None });
    let p_part = inner.sound_places.len() as u32;
    inner.sound_places.push(RowPlace { position: [0.0, -0.0, -20.12345], path: s_part, roll_off: ro_part, kind: EmitterKind::BasePart });
    let p_att = inner.sound_places.len() as u32;
    inner.sound_places.push(RowPlace { position: [f64::NAN, f64::INFINITY, f64::NEG_INFINITY], path: s_att, roll_off: ro_att, kind: EmitterKind::Attachment });

    let rows = vec![
        SoundRow {
            time: 0.01667, volume: 0.5, group_volume: 1.0, speed: 1.0, position: 0.0,
            frame: 1, voice: 1, sound: s_plain, sound_id: s_id,
            playback_region: NO_INDEX, loop_region: NO_INDEX, place: NO_INDEX, graph: NO_INDEX,
            event: SoundEvent::Play, local: false, looped: false,
        },
        // Same (time, frame), (group_volume, speed), and flat: exercises cache hits.
        SoundRow {
            time: 0.01667, volume: 0.25, group_volume: 1.0, speed: 1.0, position: -0.0,
            frame: 1, voice: 2, sound: s_escaped, sound_id: 0,
            playback_region: r0, loop_region: r1, place: p_part, graph: NO_INDEX,
            event: SoundEvent::Set, local: true, looped: true,
        },
        // Same roll_off and time/frame: exercises roll_off cache hit.
        SoundRow {
            time: 0.01667, volume: 1.0, group_volume: 1.0, speed: 1.0, position: 1.5,
            frame: 1, voice: 3, sound: s_plain, sound_id: s_id,
            playback_region: r0, loop_region: NO_INDEX, place: p_part, graph: NO_INDEX,
            event: SoundEvent::Resume, local: false, looped: true,
        },
        // Changed (time, frame), (group_volume, speed), roll_off, and non-finite floats.
        SoundRow {
            time: 0.03333, volume: f64::NAN, group_volume: 0.5, speed: 2.0, position: f64::INFINITY,
            frame: 2, voice: 4, sound: s_plain, sound_id: s_id,
            playback_region: NO_INDEX, loop_region: r1, place: p_att, graph: NO_INDEX,
            event: SoundEvent::Pause, local: false, looped: false,
        },
        SoundRow {
            time: 0.05, volume: 0.0, group_volume: 0.5, speed: 2.0, position: 12.34567,
            frame: 3, voice: 5, sound: s_escaped, sound_id: s_id,
            playback_region: NO_INDEX, loop_region: NO_INDEX, place: p_null, graph: NO_INDEX,
            event: SoundEvent::Stop, local: false, looped: false,
        },
        SoundRow {
            time: 0.06667, volume: 0.5, group_volume: 1.0, speed: 1.0, position: 2.0,
            frame: 4, voice: 6, sound: s_plain, sound_id: s_id,
            playback_region: NO_INDEX, loop_region: NO_INDEX, place: NO_INDEX, graph: NO_INDEX,
            event: SoundEvent::End, local: false, looped: false,
        },
        // Voice 2 again: renamed (head misses), in attachment (SeenOnce), repeated (Cached build), repeated again (Cached hit), then moved to part (cache invalidated).
        SoundRow {
            time: 0.08333, volume: 0.25, group_volume: 1.0, speed: 1.0, position: 0.5,
            frame: 5, voice: 2, sound: s_plain, sound_id: 0,
            playback_region: NO_INDEX, loop_region: NO_INDEX, place: p_att, graph: NO_INDEX,
            event: SoundEvent::Set, local: true, looped: true,
        },
        SoundRow {
            time: 0.08333, volume: 0.2, group_volume: 1.0, speed: 1.0, position: 0.5,
            frame: 5, voice: 2, sound: s_plain, sound_id: 0,
            playback_region: NO_INDEX, loop_region: NO_INDEX, place: p_att, graph: NO_INDEX,
            event: SoundEvent::Set, local: true, looped: true,
        },
        SoundRow {
            time: 0.08333, volume: 0.15, group_volume: 1.0, speed: 1.0, position: 0.5,
            frame: 5, voice: 2, sound: s_plain, sound_id: 0,
            playback_region: NO_INDEX, loop_region: NO_INDEX, place: p_att, graph: NO_INDEX,
            event: SoundEvent::Set, local: true, looped: true,
        },
        SoundRow {
            time: 0.08333, volume: 0.1, group_volume: 1.0, speed: 1.0, position: 0.5,
            frame: 5, voice: 2, sound: s_plain, sound_id: 0,
            playback_region: NO_INDEX, loop_region: NO_INDEX, place: p_part, graph: NO_INDEX,
            event: SoundEvent::Set, local: true, looped: true,
        },
        // Voice 3 back in the part, its id gone (head misses on soundId alone), then flat (no emitter head)
        SoundRow {
            time: 0.1, volume: 1.0, group_volume: 1.0, speed: 1.0, position: 1.6,
            frame: 6, voice: 3, sound: s_plain, sound_id: 0,
            playback_region: NO_INDEX, loop_region: NO_INDEX, place: p_part, graph: NO_INDEX,
            event: SoundEvent::Set, local: false, looped: true,
        },
        SoundRow {
            time: 0.1, volume: 1.0, group_volume: 1.0, speed: 1.0, position: 1.6,
            frame: 6, voice: 3, sound: s_plain, sound_id: 0,
            playback_region: NO_INDEX, loop_region: NO_INDEX, place: p_null, graph: NO_INDEX,
            event: SoundEvent::Set, local: false, looped: true,
        },
    ];

    let mut writer = SoundRowWriter::new(&inner.sound_strings);
    for (i, row) in rows.iter().enumerate() {
        let mut expected = Vec::new();
        compact_line(&SoundRowSer(row, &inner), &mut expected);
        let mut got = Vec::new();
        writer.write_row(&mut got, row, &inner);
        assert_eq!(
            String::from_utf8_lossy(&got),
            String::from_utf8_lossy(&expected),
            "row {i} mismatch"
        );
        // (a reader of the row as it was written before, pretty, reads the same values)
        let mut pretty = Vec::new();
        indented_serialize(&SoundRowSer(row, &inner), &mut pretty);
        assert_eq!(serde_json::from_slice::<Json>(&got).unwrap(), serde_json::from_slice::<Json>(&pretty).unwrap(), "row {i} reads otherwise");
    }
}

/// Verifies `write_json_f64` (including `write_fixed5`) against `serde_json::to_vec` bit-for-bit across
/// every 5-decimal multiple in `[-10.0, 10.0]` (`2,000,001` values), large multiples up to `±1_000_000.0`,
/// ±1 ULP perturbations, subnormals, `-0.0`, NaN (both signs), ±inf, and extreme finite values.
#[test]
fn write_json_f64_matches_serde_json_bit_for_bit() {
    let mut got = Vec::with_capacity(32);
    let mut expected = Vec::with_capacity(32);
    let mut check = |v: f64| {
        got.clear();
        expected.clear();
        write_json_f64(&mut got, v);
        serde_json::to_writer(&mut expected, &v).unwrap();
        assert_eq!(
            got, expected,
            "write_json_f64 mismatch for v={v:?} (bits=0x{:016x}): got={} expected={}",
            v.to_bits(),
            String::from_utf8_lossy(&got),
            String::from_utf8_lossy(&expected)
        );
    };
    for k in -1_000_000i64..=1_000_000i64 {
        check((k as f64) / 100_000.0);
    }
    let edges: &[f64] = &[
        0.0, -0.0, 1.0, -1.0, 0.5, -0.5,
        f64::NAN, -f64::NAN, f64::INFINITY, f64::NEG_INFINITY,
        f64::MIN_POSITIVE, -f64::MIN_POSITIVE, f64::from_bits(1), f64::from_bits((1u64 << 63) | 1),
        f64::MAX, f64::MIN,
        1e-6, -1e-6, 9e-6, -9e-6, 1e-5, -1e-5, 1.00001e-5, 9.99999e-5, 1e-4, -1e-4,
        99_999.999_99, -99_999.999_99, 100_000.0, -100_000.0,
        999_999.999_99, -999_999.999_99, 1_000_000.0, -1_000_000.0,
        1_000_000.000_01, -1_000_000.000_01, 1e7, -1e7, 1e15, 1e16, 1e20, 1e-20,
        1.0 / 3.0, -1.0 / 3.0, std::f64::consts::PI, -std::f64::consts::E,
        0.01667, 0.03333, 3.33, 10_000.0,
    ];
    for &v in edges {
        check(v);
        if v.is_finite() {
            let bits = v.to_bits();
            if let Some(next) = bits.checked_add(1) {
                check(f64::from_bits(next));
            }
            if let Some(prev) = bits.checked_sub(1) {
                check(f64::from_bits(prev));
            }
        }
    }
}

/// Verifies `write_listener_entry` matches `serde_json` (`compact_line`) byte-for-byte including special floats.
#[test]
fn write_listener_entry_matches_serde_json_byte_for_byte() {
    #[derive(Serialize)]
    struct Entry<'a> {
        cframe: Option<&'a [f64; 12]>,
        time: f64,
    }
    let cases: &[(f64, [f64; 12])] = &[
        (0.0, [0.0, 1.0, -1.0, 0.5, -0.0, 10.12345, -20.54321, 0.00001, -0.00001, 1000.0, 0.0, 1.0]),
        (0.01667, [1.0, 2.0, 3.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        (f64::NAN, [f64::INFINITY, f64::NEG_INFINITY, f64::NAN, -0.0, 1e-6, 1e7, 0.33333, -0.66667, 0.0, 1.0, -1.0, 0.5]),
    ];
    for (time, cframe) in cases.iter().map(|(time, cframe)| (*time, Some(cframe))).chain([(1.25, None)]) {
        let mut expected = Vec::new();
        compact_line(&Entry { cframe, time }, &mut expected);
        let mut got = Vec::new();
        write_listener_entry(&mut got, time, cframe);
        assert_eq!(String::from_utf8_lossy(&got), String::from_utf8_lossy(&expected));
    }
}
