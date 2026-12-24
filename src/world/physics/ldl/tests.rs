#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;
use crate::{InstanceId, world::{gravity::Body, physics::{body::Bodies, rows::Row}}};
use glam::{Mat3, Vec3};

fn prepare(direct: &mut Direct, pool: &mut SymbolPool, rows: &mut External) {
    direct.release(pool);
    direct.acquire(pool, rows);
    direct.factor(rows);
}

fn ordering(direct: &Direct, group: usize) -> *const usize {
    direct.layouts[direct.active].groups[group].mechanism.as_deref().unwrap().velocity.order.as_ptr()
}

#[test]
fn articulated_ldl_reuses_symbols_across_cadence_and_endpoint_remaps() {
    let id = |index| InstanceId { index, generation: 1 };
    let mut bodies = Bodies::default();
    for i in 0..5 {
        bodies.add(id(10), &[id(i + 1)], Body { mass: 2.0, centre: Vec3::ZERO, inertia: Mat3::IDENTITY }, i == 0);
    }
    let equation = |owner, pair| {
        let mut row = Row::point(pair, [Vec3::ZERO; 2], Vec3::X, 2.0, [f32::NEG_INFINITY, f32::INFINITY]);
        row.mechanism = Some(id(owner));
        ExternalEquation::new(row, &bodies, 1.0 / 60.0)
    };
    let mut rows = vec![(0, equation(20, [0, 1])), (1, equation(21, [1, 2])), (2, equation(22, [0, 3]))];
    let mut direct = Direct::default();
    let mut pool = SymbolPool::default();
    prepare(&mut direct, &mut pool, &mut rows);
    let slow = ordering(&direct, 0);
    let fast = ordering(&direct, 1);
    for _ in 0..12 {
        prepare(&mut direct, &mut pool, &mut rows[2..]);
        prepare(&mut direct, &mut pool, &mut rows);
    }
    assert_eq!(direct.layouts.len(), 2);
    assert_eq!(pool.slots.len(), 2);
    rows.swap(0, 1);
    rows[0].1.row.bodies[1] = 4;
    direct.release(&mut pool);
    let mut worker = Direct::default();
    prepare(&mut worker, &mut pool, &mut rows);
    assert_eq!(pool.slots.len(), 2);
    assert_eq!(ordering(&worker, 0), slow);
    assert_eq!(ordering(&worker, 1), fast);
    worker.release(&mut pool);
    prepare(&mut direct, &mut pool, &mut rows);
    assert_eq!(ordering(&direct, 0), slow);
}

#[test]
fn articulated_pose_mass_shares_linear_correction_across_coupled_rows() {
    let world = InstanceId { index: 0, generation: 1 };
    let mut bodies = Bodies::default();
    let masses = [1.0, 3.0, 8.0];
    for (i, &mass) in masses.iter().enumerate() {
        let part = InstanceId { index: i as u32 + 1, generation: 1 };
        bodies.add(world, &[part], Body { mass, centre: Vec3::ZERO, inertia: Mat3::from_diagonal(Vec3::splat(mass / 6.0)) }, false);
    }
    bodies.velocity.linear[2] = Vec3::X * 8.0;
    let mut rows = Vec::new();
    for (pair, target) in [([0, 1], 2.0), ([1, 2], 1.0)] {
        for mut row in Row::pivot(pair, [Vec3::ZERO; 2]) {
            row.position_target = Some(target * row.jacobian[1].linear.x);
            if pair == [0, 1] { row.use_joint_pose_mass(); }
            rows.push((rows.len(), ExternalEquation::new(row, &bodies, 1.0 / 240.0)));
        }
    }
    let mut direct = Direct::default();
    let mut pool = SymbolPool::default();
    prepare(&mut direct, &mut pool, &mut rows);
    direct.solve(&mut rows, &mut bodies.velocity, false);
    direct.solve(&mut rows, &mut bodies.correction, true);
    direct.finish_pose(&rows, &bodies.velocity, &mut bodies.correction);
    let total: f32 = masses.iter().map(|m| m.powf(0.3)).sum();
    let first = -(2.0 * masses[1].powf(0.3) + 3.0 * masses[2].powf(0.3)) / total;
    for (i, delta) in [0.0, 2.0, 3.0].into_iter().enumerate() {
        assert!((bodies.velocity.linear[i].x - 64.0 / 12.0).abs() < 0.00001);
        assert!((bodies.correction.linear[i].x - (first + delta)).abs() < 0.00001);
        assert_eq!(bodies.correction.spin[i], Vec3::ZERO);
    }
}

#[test]
fn articulated_ldl_respects_compliance_and_independent_warm_impulses() {
    let world = InstanceId { index: 0, generation: 1 };
    let mut bodies = Bodies::default();
    for i in 0..2 {
        let part = InstanceId { index: i + 1, generation: 1 };
        bodies.add(world, &[part], Body { mass: 2.0, centre: Vec3::ZERO, inertia: Mat3::IDENTITY }, i == 0);
    }
    let dt = 1.0 / 60.0;
    let mut rows: Vec<_> = Row::pivot([0, 1], [Vec3::ZERO; 2]).into_iter().enumerate().map(|(i, mut row)| {
        row.compliance = 1.0;
        row.target = if i == 1 { 3.0 } else { 0.0 };
        row.position_target = Some(if i == 1 { -2.0 } else { 0.0 });
        (i, ExternalEquation::new(row, &bodies, dt))
    }).collect();
    let mut direct = Direct::default();
    let mut pool = SymbolPool::default();
    prepare(&mut direct, &mut pool, &mut rows);
    for _ in 0..2 {
        direct.solve(&mut rows, &mut bodies.velocity, false);
        direct.solve(&mut rows, &mut bodies.correction, true);
    }
    direct.finish_pose(&rows, &bodies.velocity, &mut bodies.correction);
    assert!((bodies.velocity.linear[1].y - 1.5).abs() < 0.000002);
    assert!((bodies.correction.linear[1].y + 1.0).abs() < 0.000002);
    assert!((rows[1].1.row.impulse - 3.0).abs() < 0.000002);
    assert!((rows[1].1.position_impulse + 2.0).abs() < 0.000002);
    direct.release(&mut pool);
    let mut row = rows[1].1.row;
    row.position_target = Some(f32::NAN);
    let mut kinetic_only = [(0, ExternalEquation::new(row, &bodies, dt))];
    assert!(kinetic_only[0].1.row.position_target.is_none());
    prepare(&mut direct, &mut pool, &mut kinetic_only);
    direct.solve(&mut kinetic_only, &mut bodies.correction, true);
    assert!((bodies.correction.linear[1].y + 1.0).abs() < 0.000002);
}

#[test]
fn articulated_offset_pivots_follow_the_chord_of_a_finite_rotation() {
    let world = InstanceId { index: 0, generation: 1 };
    let mut bodies = Bodies::default();
    let dt = 1.0 / 60.0;
    for i in 0..4 {
        let part = InstanceId { index: i + 1, generation: 1 };
        let centre = Vec3::X * i as f32;
        bodies.add(world, &[part], Body { mass: 2.0, centre, inertia: Mat3::IDENTITY }, i == 0);
        bodies.velocity.spin[i as usize] = Vec3::Z * (18.0 * i as f32);
        bodies.velocity.linear[i as usize] = Vec3::Y * (-2.0 * i as f32);
    }
    let links = [[0, 1], [2, 1], [2, 3]];
    let offsets = |[a, b]: [usize; 2]| {
        let r = Vec3::X * if b > a { 0.5 } else { -0.5 };
        [r, -r]
    };
    let mut rows = Vec::new();
    for pair in links {
        for mut row in Row::pivot(pair, offsets(pair)) {
            row.position_target = Some(0.0);
            rows.push((rows.len(), ExternalEquation::new(row, &bodies, dt)));
        }
    }
    let mut direct = Direct::default();
    let mut pool = SymbolPool::default();
    prepare(&mut direct, &mut pool, &mut rows);
    direct.finish_pose(&rows, &bodies.velocity, &mut bodies.correction);
    for pair in links {
        let at = |i: usize, r: Vec3| bodies.pos[i] + dt * (bodies.velocity.linear[i] + bodies.correction.linear[i])
            + Quat::from_scaled_axis(dt * (bodies.velocity.spin[i] + bodies.correction.spin[i])) * r;
        let [a, b] = pair;
        let [ra, rb] = offsets(pair);
        assert!((at(b, rb) - at(a, ra)).length() < 0.000002);
    }
    assert_eq!(bodies.velocity.linear[3], Vec3::NEG_Y * 6.0);
    // Filtering a row or reaching the next owner must not complete an unrelated pivot.
    rows[1].1.row.mechanism = Some(world);
    rows[4].0 += 1;
    prepare(&mut direct, &mut pool, &mut rows);
    let keys = &direct.layouts[direct.active].keys;
    assert!(!keys[0].pivot && !keys[3].pivot && keys[6].pivot);
}

#[test]
fn articulated_ldl_solves_a_branched_loop_and_keeps_unrelated_factors() {
    let world = InstanceId { index: 0, generation: 1 };
    let mut bodies = Bodies::default();
    for i in 0..7 {
        let part = InstanceId { index: i + 1, generation: 1 };
        let mass = if i == 3 { 1000.0 } else { 1.0 };
        bodies.add(world, &[part], Body { mass, centre: Vec3::ZERO, inertia: Mat3::IDENTITY }, i == 0);
    }
    let equality = |[a, b]: [usize; 2], pose: bool| {
        let mut row = Row::point([a, b], [Vec3::ZERO; 2], Vec3::Y, b as f32 - a as f32,
            [f32::NEG_INFINITY, f32::INFINITY]);
        row.position_target = pose.then_some(0.5 * row.target);
        ExternalEquation::new(row, &bodies, 1.0 / 60.0)
    };
    let mut rows: Vec<_> = [([0, 1], true), ([1, 2], true), ([2, 3], false), ([3, 1], false),
        ([2, 4], true), ([0, 5], true), ([5, 6], true)].into_iter()
        .enumerate().map(|(i, (link, pose))| (i, equality(link, pose))).collect();
    let mut direct = Direct::default();
    let mut pool = SymbolPool::default();
    prepare(&mut direct, &mut pool, &mut rows);
    assert_eq!(pool.slots.len(), 2);
    let unrelated = ordering(&direct, 1);
    direct.solve(&mut rows, &mut bodies.velocity, false);
    direct.solve(&mut rows, &mut bodies.correction, true);
    for (_, eq) in &rows {
        assert!((eq.speed(&bodies.velocity) - eq.row.target).abs() < 0.002);
        if let Some(target) = eq.row.position_target {
            assert!((eq.speed(&bodies.correction) - target).abs() < 0.0005);
        }
    }
    assert_eq!(bodies.correction.linear[3], Vec3::ZERO);
    rows.remove(2);
    prepare(&mut direct, &mut pool, &mut rows);
    assert_eq!(ordering(&direct, 1), unrelated);
}
