#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;
use glam::Vec3;

#[test]
fn rigid_physics_removes_a_nonfinite_assembly_after_its_first_published_pose() {
    let id = |index| InstanceId { index, generation: 1 };
    let parts = [id(6), id(7)];
    let mut bodies = Bodies::default();
    let body = crate::world::gravity::Body { mass: 2.0, centre: Vec3::Y * 128.0, inertia: glam::Mat3::IDENTITY };
    let lane = bodies.add(id(1), &parts, body, false);
    bodies.meta[lane].start = body.centre;
    bodies.rot[lane] = glam::Quat::from_array([f32::NAN; 4]);
    assert!(!below_height(&bodies, lane, -500.0));
    bodies.meta[lane].start_rot = bodies.rot[lane];
    assert!(below_height(&bodies, lane, -500.0));
}
