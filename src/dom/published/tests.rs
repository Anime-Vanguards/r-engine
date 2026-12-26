use super::*;
use glam::Quat;

#[test]
fn walking_batch_stops_at_an_edited_part_and_keeps_version_counts() {
    let r = crate::Reflection::shared().unwrap();
    let names = ["CFrame", "Velocity", "AssemblyLinearVelocity", "AssemblyAngularVelocity", "RotVelocity"]
        .map(|name| r.name_id(name).unwrap());
    let [cf, v, al, aa, rv] = names;
    let mut dom = Dom::new();
    let parts = [(); 3].map(|_| dom.create(&r, r.class_id("Part").unwrap()));
    let mut spare = None;
    let delta = crate::dom::assembly_turn(Vec3::ZERO, Vec3::Y, Quat::IDENTITY);
    for id in parts {
        for _ in 0..2 {
            dom.write_part_motion::<false>(id, cf, v, Some(al), Some(aa), Some(rv), Vec3::Y, None,
                Quat::IDENTITY, Some(Vec3::ZERO), Vec3::X, Vec3::Z, &mut spare, Some(&delta));
        }
    }
    dom.at_mut(parts[1]).store(v, Value::Nil);
    let old = parts.map(|p| dom.at(p).version);
    let before = dom.write_version;
    let mut out = [(0, Vec3::ZERO); 3];
    let count = dom.write_assembly(&parts, names, &delta, (Vec3::ZERO, Vec3::Y), (Vec3::Y, Vec3::X), &mut out);
    assert_eq!(count, 1);
    let changes = out[0].0.count_ones();
    assert_eq!(changes, 5);
    assert_eq!(dom.write_version, before + u64::from(changes));
    assert_eq!(parts.map(|p| dom.at(p).version), [old[0] + changes, old[1], old[2]]);
    assert_eq!(Vec3::from(dom.part_frame(parts[0], cf).translation), Vec3::Y * 3.0);
}

#[test]
fn walking_batch_published_properties_keep_snapshots_versions_and_write_order() {
    let r = crate::Reflection::shared().unwrap();
    let [cf, v, al, aa, rv] = ["CFrame", "Velocity", "AssemblyLinearVelocity", "AssemblyAngularVelocity", "RotVelocity"]
        .map(|name| r.name_id(name).unwrap());
    let mut dom = Dom::new();
    let parts = [(); 2].map(|_| dom.create(&r, r.class_id("Part").unwrap()));
    let mut spare = None;
    let mut retained = Vec::new();
    for index in 0..20 {
        let centre = Vec3::new(1.0, -2.0, 3.0);
        let moved = Vec3::new(0.1, -0.0, -0.3);
        let turn = Quat::from_rotation_y(0.012);
        let delta = crate::dom::assembly_turn(centre, moved, turn);
        let written = parts.map(|part| {
            dom.write_part_motion::<false>(part, cf, v, Some(al), Some(aa), Some(rv), moved, None,
                turn, Some(centre), Vec3::Z, Vec3::Y, &mut spare, (part == parts[1]).then_some(&delta))
        });
        assert_eq!(written[0], written[1]);
        let [a, b] = parts.map(|id| dom.at(id));
        assert_eq!(a.version, b.version);
        assert_eq!(a.props.len(), b.props.len());
        if index == 3 { assert!(matches!(b.props, Props::Published(..))); }
        if index > 8 { assert!(matches!(b.props, Props::Edited(..))); }
        if index % 3 == 0 {
            for ((name, value), (other, actual)) in a.props.iter().zip(b.props.iter()) {
                assert_eq!(name, other);
                assert!(value.same(actual) && value.same(b.stored(name).unwrap()));
            }
            retained.push((a.stored(cf).unwrap().clone(), b.stored(cf).unwrap().clone()));
        }
        if index == 8 {
            for id in parts { dom.at_mut(id).store(v, Value::Nil); }
        }
    }
    for (original, snapshot) in retained { assert!(original.same(&snapshot)); }
}
