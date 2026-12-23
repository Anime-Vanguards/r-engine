use glam::{Affine3A, DVec3, Vec3};

use super::{Polytope, Rounded, overlap};

/// A cylinder of a length and a diameter, tilted, is lifted off a floor until its lowest point is as far under its centre as a
/// client's (tools/parity/probes/model_move_lift_cylinder.luau)
#[test]
fn a_lifted_cylinder_stands_on_its_rounded_rim() {
    let floor = Affine3A::from_translation(Vec3::new(0.0, -1.0, 0.0));
    let floor = Polytope::of_box(&floor, Vec3::new(10.0, 1.0, 10.0));
    for (length, across, tilt, height) in [
        (2.0, 2.0, 0.05, 1.046_321_5),
        (2.0, 2.0, 0.5, 1.339_180_7),
        (2.0, 2.0, 1.0, 1.362_682_6),
        (2.0, 2.0, 1.5, 1.064_821_7),
        (2.0, 1.0, 0.25, 0.721_047_16),
        (4.0, 4.0, 1.0, 2.744_458_2),
    ] {
        let axis = DVec3::new(f64::cos(tilt), f64::sin(tilt), 0.0);
        let meets = |height: f64| overlap(&Rounded::cylinder(DVec3::Y * height, axis, length / 2.0, across / 2.0), &Rounded::Flat(&floor), 0.0);
        assert!(meets(height - 4e-5), "{length} by {across} tilted {tilt} is clear below {height}");
        assert!(!meets(height + 4e-5), "{length} by {across} tilted {tilt} still meets the floor above {height}");
    }
}
