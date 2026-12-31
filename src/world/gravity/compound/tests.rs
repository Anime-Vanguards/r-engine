use super::*;

/// Of equal priorities the first listed is added first: 1.1 + 2.3 + 3.7 is a float step off 3.7 + 2.3 + 1.1.
#[test]
fn equal_siblings_add_up_in_list_order() {
    let mut compound = CompoundMass::default();
    compound.push(None, Vec3::ZERO, 0.0, SiblingOrder::default());
    for mass in [1.1, 2.3, 3.7] {
        compound.push(Some((0, Affine3A::IDENTITY)), Vec3::ZERO, mass, SiblingOrder::default());
    }
    assert_eq!(compound.reduce().0.to_bits(), (1.1f32 + 2.3 + 3.7).to_bits());
    assert_ne!((1.1f32 + 2.3 + 3.7).to_bits(), (3.7f32 + 2.3 + 1.1).to_bits());
}

#[test]
fn released_siblings_swap_only_when_the_parent_is_last() {
    // release_checks, children released in order 1, 2, 4, 3. Child 4 has the highest priority.
    for (parent, mass, centre) in [(0, 14.57, 5.693892), (4, 14.57, 5.693892), (7, 14.570001, 5.693891)] {
        let mut compound = CompoundMass::default();
        compound.push(None, Vec3::ZERO, 1.3, SiblingOrder { priority: 100, released: parent });
        for (i, (m, released)) in [(1.1, 2), (2.3, 3), (3.7, 6), (6.17, 5)].into_iter().enumerate() {
            let frame = Affine3A::from_translation(Vec3::X * (2 * (i + 1)) as f32);
            compound.push(Some((0, frame)), Vec3::ZERO, m, SiblingOrder { priority: (i + 1) as i64, released });
        }
        let (got, point, _) = compound.reduce();
        assert_eq!((got, point.x), (mass, centre));
    }
}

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
