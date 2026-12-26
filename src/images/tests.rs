use super::*;
use crate::Options;

/// The combine types byte for byte as a 0.747 client combines them (tools/parity/probes/editable_image_draw.luau: a few of
/// its 600 pixels, the fused sum's included).
#[test]
fn combine_types_follow_a_client() {
    let unit = |pixel: [u8; 4]| pixel.map(|b| f32::from(b) / 255.0);
    let cases: [(&str, [u8; 4], [u8; 4], [u8; 4]); 8] = [
        ("BlendSourceOver", [200, 50, 25, 64], [10, 100, 230, 64], [118, 71, 112, 111]),
        ("BlendSourceOver", [200, 50, 25, 0], [10, 100, 230, 0], [10, 100, 230, 0]),
        ("AlphaBlend", [200, 50, 25, 64], [10, 100, 230, 128], [57, 87, 178, 111]),
        ("AlphaBlend", [200, 50, 25, 153], [10, 100, 200, 160], [124, 70, 94, 155]),
        ("Add", [200, 50, 25, 64], [10, 100, 230, 255], [60, 112, 236, 255]),
        ("Subtract", [200, 50, 25, 1], [10, 100, 230, 1], [10, 100, 230, 0]),
        ("Multiply", [200, 50, 25, 64], [10, 100, 230, 64], [8, 20, 23, 17]),
        ("Overwrite", [200, 50, 25, 0], [10, 100, 230, 255], [200, 50, 25, 0]),
    ];
    for (kind, source, target, want) in cases {
        assert_eq!(combine(kind, unit(source), target, false, 1.0), want, "{kind} {source:?} over {target:?}");
    }
    // a solid draw keeps its own colour where the alpha comes out 0, and an edge pixel's share mixes Overwrite
    assert_eq!(combine("BlendSourceOver", unit([204, 51, 25, 0]), [10, 100, 230, 0], true, 1.0), [204, 51, 25, 0]);
    assert_eq!(combine("BlendSourceOver", [1.0, 1.0, 1.0, 1.0], [0, 0, 0, 0], true, 0.625), [255, 255, 255, 159]);
}

#[test]
fn rectangle_overwrite_matches_individual_pixels() {
    let initial: [u8; 13 * 5 * 4] = std::array::from_fn(|i| i as u8);
    for lock in [AlphaLock::Default, AlphaLock::LockCanvasAlpha, AlphaLock::LockCanvasColor] {
        let kind = Blend { kind: CombineType::Overwrite, lock };
        for colour in [[-0.1, 0.5, 1.25, 1.0], [0.25, 0.75, 0.0, 0.0], [1.0, 0.0, 0.5, 0.5]] {
            for bounds in [[0.0, 0.0, 13.0, 5.0], [2.0, 1.0, 11.0, 4.0], [12.0, 4.0, 13.0, 5.0]] {
                let area = Area::new(13, initial.len(), bounds).unwrap();
                let mut actual = initial;
                draw_colour(&mut actual, area, kind, colour);
                let mut expected = initial;
                for y in area.y1..area.y2 {
                    for x in area.x1..area.x2 {
                        let i = area.offset(x, y);
                        let old = initial[i..i + 4].try_into().unwrap();
                        expected[i..i + 4].copy_from_slice(&blend(kind, colour, old, true, 1.0));
                    }
                }
                assert_eq!(actual, expected, "{lock:?} {colour:?} {bounds:?}");
            }
        }
    }
}

/// A draw's area and image are refused, nothing drawn, unless they lie inside the bytes they name: a clip of a box with a
/// NaN or infinite side (the Luau loop over it drew nothing), out of order, past the target, or an image short of its size.
#[test]
fn a_draw_outside_its_pixels_draws_nothing() {
    assert!(Area::new(4, 64, [0.0, 0.0, 4.0, 4.0]).is_some());
    for bad in [[f64::NAN, 0.0, 4.0, 4.0], [0.0, 0.0, f64::INFINITY, 4.0], [2.0, 0.0, 2.0, 4.0], [0.0, 0.0, 5.0, 1.0], [0.0, 0.0, 4.0, 5.0], [0.5, 0.0, 4.0, 4.0], [-1.0, 0.0, 4.0, 4.0]] {
        assert!(Area::new(4, 64, bad).is_none(), "{bad:?}");
    }
    assert!(Source::new(None, 64, 4, 4).is_some());
    assert!(Source::new(None, 60, 4, 4).is_none() && Source::new(None, 64, 0, 4).is_none());
    // an image drawn into itself reads what the draw has written: a 2x1 image moved right by one, its first pixel twice
    let mut pixels = [10, 20, 30, 255, 40, 50, 60, 255];
    let area = Area::new(2, 8, [0.0, 0.0, 2.0, 1.0]).unwrap();
    draw_image(&mut pixels, area, CombineType::Overwrite.into(), Source::new(None, 8, 2, 1).unwrap(), [0.0, 0.0]);
    assert_eq!(pixels, [10, 20, 30, 255, 40, 50, 60, 255]);
    let area = Area::new(2, 8, [1.0, 0.0, 2.0, 1.0]).unwrap();
    draw_image(&mut pixels, area, CombineType::Overwrite.into(), Source::new(None, 8, 2, 1).unwrap(), [1.0, 0.0]);
    assert_eq!(pixels, [10, 20, 30, 255, 10, 20, 30, 255]);
}

#[test]
fn overwrite_copies_clipped_rows_and_respects_channel_locks() {
    let bytes: Vec<u8> = (0..=255).collect();
    let source = Source::new(Some(&bytes), bytes.len(), 8, 8).unwrap();
    let mut full = [0; 256];
    let area = Area::new(8, full.len(), [0.0, 0.0, 8.0, 8.0]).unwrap();
    draw_image(&mut full, area, CombineType::Overwrite.into(), source, [0.0, 0.0]);
    assert_eq!(full.as_slice(), bytes);

    // If the clip extends outside the source, the uncovered pixels keep their old values.
    full.fill(217);
    draw_image(&mut full, area, CombineType::Overwrite.into(), source, [0.0, 1.0]);
    assert_eq!(&full[..32], &[217; 32]);
    assert_eq!(&full[32..], &bytes[..224]);

    // Different strides, clipped at the left, with untouched pixels on both sides of the area.
    let area = Area::new(7, 84, [1.0, 1.0, 6.0, 3.0]).unwrap();
    for lock in [AlphaLock::Default, AlphaLock::LockCanvasAlpha, AlphaLock::LockCanvasColor] {
        let kind = Blend { kind: CombineType::Overwrite, lock };
        let mut target = [217; 84];
        let mut expected = target;
        for y in 1..3 {
            for x in 1..6 {
                put(&mut expected, area.offset(x, y), kind, source.texel(&[], x + 2, y - 1), false);
            }
        }
        draw_image(&mut target, area, kind, source, [-2.0, 1.0]);
        assert_eq!(target, expected, "{lock:?}");
    }
}

#[test]
fn save_does_not_overwrite_existing_snapshot_from_reused_pid() {
    let pid = std::process::id();
    let root = crate::test_temp::Temp::new("images-pid-reuse");
    let engine = Engine::new(Options { repo: root.clone(), ..Options::default() }).unwrap();
    let directory = crate::state_dir(&engine.options.repo).join("editable-images");
    std::fs::create_dir_all(&directory).unwrap();

    let start = NEXT.load(Ordering::Relaxed);
    let sentinel = b"existing snapshot from prior process";
    let mut preexisting = Vec::new();
    for index in start..start + 16 {
        let path = directory.join(format!("{pid}-{index}.png"));
        std::fs::write(&path, sentinel).unwrap();
        preexisting.push(path);
    }

    let rgba = [255, 0, 0, 255];
    let saved = save(&engine, 1, 1, &rgba).expect("save should pick a free snapshot name");
    let saved_bytes = std::fs::read(&saved).unwrap();
    let decoded = decode(&saved_bytes).unwrap();

    let intact = preexisting.iter().all(|p| std::fs::read(p).is_ok_and(|b| b == sentinel));
    let distinct = !preexisting.contains(&saved);

    for path in &preexisting {
        let _ = std::fs::remove_file(path);
    }
    let _ = std::fs::remove_file(&saved);

    assert!(distinct, "save reused an existing snapshot path: {}", saved.display());
    assert!(intact, "save overwrote a pre-existing snapshot from a reused PID");
    assert_eq!((decoded.width, decoded.height, decoded.rgba), (1, 1, rgba.to_vec()));
}

#[test]
fn create_snapshot_advances_past_colliding_indices() {
    let dir = crate::test_temp::Temp::new("images-create-new");
    let first = dir.join("4242-0.png");
    let second = dir.join("4242-1.png");
    std::fs::write(&first, b"first").unwrap();
    std::fs::write(&second, b"second").unwrap();

    let next = AtomicU64::new(0);
    let (path, file) = create_snapshot(&dir, 4242, &next).unwrap();
    drop(file);
    let expected = dir.join("4242-2.png");
    let first_ok = std::fs::read(&first).unwrap() == b"first";
    let second_ok = std::fs::read(&second).unwrap() == b"second";
    let next_after = next.load(Ordering::Relaxed);

    assert_eq!(path, expected);
    assert_eq!(next_after, 3);
    assert!(first_ok && second_ok);
}
