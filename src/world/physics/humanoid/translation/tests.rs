use super::*;

#[test]
fn humanoid_translation_rejects_a_replaced_support_or_written_pose_and_velocity() {
    let root = InstanceId { index: 17, generation: 1 };
    let floor = InstanceId { index: 13, generation: 1 };
    let group = Opening { body: 3, root, floor, closing_tick: 17, centre: Vec3::new(1.0, 3.0, 0.0), root_y: 3.0 };
    let h = 1.0 / 240.0;
    let velocity = Vec3::X * 12.0;
    let reached = group.centre + velocity * h;
    assert!(group.continues(3, root, floor, 17, reached, velocity * h));
    assert!(!group.continues(3, root, root, 17, reached, velocity * h));
    assert!(!group.continues(3, root, floor, 18, reached, velocity * h));
    assert!(!group.continues(3, root, floor, 17, reached + Vec3::Y, velocity * h));
    assert!(!group.continues(3, root, floor, 17, reached, (velocity + Vec3::Z) * h));
}
