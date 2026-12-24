#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;
use crate::{InstanceId, world::gravity::Body};

#[test]
fn articulated_tension_changes_only_transverse_response_for_this_solve() {
    let world = InstanceId { index: 0, generation: 1 };
    let mut bodies = Bodies::default();
    for index in 1..=2 {
        let part = InstanceId { index, generation: 1 };
        bodies.add(world, &[part], Body { mass: 1.0, centre: Vec3::ZERO, inertia: Mat3::IDENTITY }, index == 1);
    }
    bodies.meta[1].prepared = true;
    bodies.meta[1].stride = 1;
    bodies.inv_inertia[1] = Mat3::IDENTITY;
    bodies.velocity.spin[1] = Vec3::new(1.0, 2.0, 0.0);
    let mut rows = Row::pivot([0, 1], [Vec3::ZERO, Vec3::X]);
    let tick = Substep { index: 0, dt: 0.25, gravity: Vec3::ZERO };
    let mut stiffness = PointStiffness::default();
    rows[0].impulse = 4.0;
    stiffness.apply(&mut bodies, &rows, &[], tick);
    assert!(stiffness.load.is_empty());
    rows[1].mechanism = Some(world);
    stiffness.apply(&mut bodies, &rows, &[0], tick);
    assert!(stiffness.load.is_empty());
    rows[1].mechanism = None;
    rows[0].impulse = -4.0;
    stiffness.apply(&mut bodies, &rows, &[0], tick);
    assert!(stiffness.load.is_empty());

    rows[0].impulse = 4.0;
    stiffness.apply(&mut bodies, &rows, &[0], tick);
    assert_eq!(bodies.inv_inertia[1], Mat3::from_diagonal(Vec3::new(1.0, 0.5, 0.5)));
    assert_eq!(bodies.velocity.spin[1], Vec3::new(1.0, 1.0, 0.0));
    stiffness.restore_inertia(&mut bodies);
    assert_eq!(bodies.inv_inertia[1], Mat3::IDENTITY);
    assert_eq!(bodies.velocity.spin[1], Vec3::new(1.0, 1.0, 0.0));
}
