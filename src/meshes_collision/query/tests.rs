use super::*;

#[test]
fn inconclusive_support_bounds_find_a_graze_in_bounded_work() {
    let path = DVec3::new(4.0, 0.0, 0.0);
    for (height, touches) in [(1.0, true), (1.0001, false)] {
        let mut samples = 0;
        let hit = first_contact(path, 4.0, |t, exact| {
            samples += 1;
            let offset = DVec3::new(4.0*t - 1.5, height, 0.0);
            let normal = offset.normalize();
            let distance = offset.length() - 1.0;
            Some(Proximity { distance, plane_gap: if exact { distance } else { 0.0 }, normal, target: normal })
        });
        assert_eq!(hit.is_some(), touches);
        if let Some((t, _, _)) = hit { assert!((4.0*t - 1.5).abs() < 0.00015); }
        assert!(samples <= 66);
    }
}
