use super::*;

#[test]
fn default_union_and_two_sided_sheet_from_the_authored_scene() {
    // Two disjoint local blocks and a two-triangle 6-by-3 sheet, saved by Studio 0.747.
    let union = base64::decode("Q1NHUEhTCAAAAAYAKLUv/WAEAHUDANQDAgAAABAAAAAYAAAACAAAAAwALsBAwAAAwL9AQAAAwD8p7lMLtxsAAAA/AAAAwD/AQIAAwL8APwA/wL+AvxegcNRGxvoGACsg2g5OXJIjcdApLwDZnLf4ub/vy34Yk9PD6Bx4lrXWCdeZwzBT").unwrap();
    assert_eq!(fidelity(&union), Some("Default"));
    assert_eq!(bounds(&union), Some((Vec3::new(-3.0, -1.5, -1.5), Vec3::new(3.0, 1.5, 1.5))));
    let Geometry::Pieces(pieces) = decode(&union).unwrap() else { panic!("union decoded as box") };
    assert_eq!(pieces.iter().map(Vec::len).collect::<Vec<_>>(), [8, 8]);
    let sheet = base64::decode("Q1NHUEhTCAAAAAIAKLUv/SC0vQEAmAB4QMDAvwAAQEA/AgwBAwIBDMAQgHByc3sQb2DgHYP307izPxQZyNcCgJWsoDK95IBhzTkBOQ==").unwrap();
    let Geometry::Pieces(triangles) = decode(&sheet).unwrap() else { panic!("sheet decoded as box") };
    assert_eq!(triangles.iter().map(Vec::len).collect::<Vec<_>>(), [3, 3]);
    assert!(triangles.iter().flatten().all(|v| v.y == 0.0));
}

fn stream(header: [u32; 9], explicit: &[u32], connectivity: &[u8], points: &[Vec3]) -> Vec<u8> {
    let mut payload = Vec::new();
    for value in header { payload.extend(value.to_le_bytes()); }
    payload.resize(60, 0);
    for word in explicit { payload.extend(word.to_le_bytes()); }
    payload.extend(connectivity);
    for point in points {
        for value in point.to_array() { payload.extend(value.to_le_bytes()); }
    }
    let mut result = b"CSGPHS\x08\0\0\0\x02\0".to_vec();
    result.extend(zstd::stream::encode_all(payload.as_slice(), 1).unwrap());
    result
}

#[test]
fn saved_geometry_keeps_two_convex_pieces_across_a_partial_word() {
    let mut vertices = Vec::new();
    for x_center in [-3.0, 3.0] {
        for x in [-1.0, 1.0] { for y in [-1.0, 1.0] { for z in [-1.0, 1.0] {
            vertices.push(Vec3::new(x_center + x, y, z));
        } } }
    }
    let header = [2, 16, 24, 8, 12, 0, 46, 8, 192];
    let connectivity = [81, 110, 183, 40, 183, 27, 0, 0];
    let Geometry::Pieces(pieces) = decode(&stream(header, &[], &connectivity, &vertices)).unwrap() else { panic!("expected saved hulls") };
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0], vertices[..8]);
    assert_eq!(pieces[1], vertices[8..]);
    let mut wrong = header;
    wrong[0] = 1;
    assert!(decode(&stream(wrong, &[], &connectivity, &vertices)).is_none());
}

#[test]
fn saved_geometry_preserves_a_flat_triangle_and_ignores_its_duplicate_winding() {
    let mut explicit = vec![2, 0, 6, 0, 1, 2, 2, 1, 0, 2, 0, 9];
    let points = [Vec3::ZERO, Vec3::X, Vec3::Z];
    explicit.extend(points.iter().flat_map(|p| p.to_array().map(f32::to_bits)));
    let header = [0, 0, 0, 0, 0, explicit.len() as u32 * 4, 0, 0, 0];
    let Geometry::Pieces(pieces) = decode(&stream(header, &explicit, &[], &[])).unwrap() else { panic!("expected a triangle") };
    assert_eq!(pieces, [points.to_vec()]);
    explicit[4] = 50;
    assert!(decode(&stream(header, &explicit, &[], &[])).is_none());
}

#[test]
fn saved_geometry_distinguishes_a_box_from_missing_or_incomplete_data() {
    let boxed = b"CSGPHS\0\0\0\0BLOCK";
    assert!(matches!(decode(boxed), Some(Geometry::Box)));
    assert!(decode(&boxed[..14]).is_none());
    assert!(decode(b"").is_none());
    assert!(decode(b"CSGPHS\x08\0\0\0\x03\0").is_none());
    let enormous = [1, 4, 4, 4, 4, u32::MAX, 7, 4, 48];
    assert!(decode(&stream(enormous, &[], &[47, 0, 0, 0], &[Vec3::ZERO; 4])).is_none());
}
