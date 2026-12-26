use super::*;

#[test]
fn collision_summary_patch_area_spans_the_points_in_any_order() {
    let square = [Vec3::new(0.0, 1.0, 0.0), Vec3::new(2.0, 1.0, 2.0), Vec3::new(2.0, 1.0, 0.0), Vec3::new(0.0, 1.0, 2.0)];
    assert!((patch_area(square.iter().copied(), Vec3::Y) - 4.0).abs() < 1e-4);
    assert!((patch_area(square[..3].iter().copied(), Vec3::NEG_Y) - 2.0).abs() < 1e-4);
    assert_eq!(patch_area(square[..2].iter().copied(), Vec3::Y), 0.0);
}
