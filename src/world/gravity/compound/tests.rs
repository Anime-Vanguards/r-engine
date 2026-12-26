use super::*;

#[test]
fn sibling_priority_selects_the_recorded_sum() {
    for (priorities, bits) in [([-10, -20, -30], 18.416_666_f32.to_bits()), ([-20, -30, -10], 18.416_668_f32.to_bits())] {
        let mut compound = CompoundMass::default();
        compound.push(None, Vec3::ZERO, 4.0 / 3.0, SiblingOrder { priority: 100, released: 0 });
        for (mass, priority) in [6.25, 4.0 / 3.0, 9.5].into_iter().zip(priorities) {
            compound.push(Some((0, Affine3A::IDENTITY)), Vec3::ZERO, mass, SiblingOrder { priority, released: 0 });
        }
        assert_eq!(compound.reduce().0.to_bits(), bits);
    }
}
