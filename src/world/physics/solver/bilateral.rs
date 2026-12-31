//! After the ordinary contact sweeps, finish unbounded rows independently
//! on each group of bodies. Only the longer or stiff groups need CG.
use super::{BodyVel, ExternalEquation, Islands, SWEEPS};
use glam::{Quat, Vec3};

mod cg;

type Rows = [(usize, ExternalEquation)];

#[derive(Default)]
pub(super) struct Bilateral {
    islands: Islands,
    group: Vec<usize>,
    groups: Vec<Group>,
    indices: Vec<usize>,
    pins: Vec<Pin>,
    cg: cg::Scratch,
}

#[derive(Default)]
struct Group {
    start: usize,
    end: usize,
    pose: bool,
    joint_mass: bool,
    coupled: bool,
    warm: bool,
    ratio: f32,
}

impl Group {
    // A cold chain needs to propagate the first load to the support. Once warm,
    // a few local sweeps suffice unless neighbouring masses differ greatly.
    fn use_cg(&self) -> bool { self.coupled && (self.ratio > 100.0 || (!self.warm && self.end - self.start >= 64)) }

    fn sweeps(&self, used_cg: bool, pose: bool) -> (usize, f32) {
        if used_cg { return (2, 1.0); }
        if !self.coupled { return (if self.pose { SWEEPS } else { 1 }, 1.0); }
        if self.end - self.start >= 64 { return if pose { (16, 1.85) } else { (48, 1.94) }; }
        if self.end - self.start >= 24 { (96, 1.5) } else { (64, 1.0) }
    }
}

impl Bilateral {
    pub(super) fn prepare(&mut self, rows: &mut Rows, bodies: usize) {
        self.groups.clear();
        self.indices.clear();
        if !rows.iter().any(|(_, eq)| eq.bilateral()) { return; }
        self.islands.begin(bodies, &[]);
        self.group.resize(bodies, 0);
        for (_, eq) in rows.iter().filter(|(_, eq)| eq.bilateral()) {
            for (id, mobile) in eq.row.bodies.into_iter().zip(eq.mobile) {
                if mobile {
                    self.islands.activate(id);
                    self.group[id] = usize::MAX;
                }
            }
        }
        for (_, eq) in &*rows {
            let [a, b] = eq.row.bodies;
            if eq.bilateral() && eq.mobile == [true; 2] && a != b { self.islands.join(a, b); }
        }
        let root = |islands: &mut Islands, eq: &ExternalEquation| islands.root(eq.row.bodies[usize::from(!eq.mobile[0])]);
        let mut count = 0;
        for (_, eq) in rows.iter().filter(|(_, eq)| eq.bilateral()) {
            let slot = &mut self.group[root(&mut self.islands, eq)];
            if *slot == usize::MAX {
                *slot = self.groups.len();
                self.groups.push(Group::default());
            }
            let g = &mut self.groups[*slot];
            g.end += 1;
            count += 1;
            g.warm |= eq.row.impulse != 0.0;
            g.pose |= eq.row.position_target.is_some();
            g.joint_mass |= eq.needs_joint_pose_mass();
            if eq.mobile == [true; 2] && eq.row.bodies[0] != eq.row.bodies[1] {
                g.coupled = true;
                let [a, b] = eq.response.map(|j| j.linear.abs().max_element());
                if a.min(b) > 0.0 { g.ratio = g.ratio.max(a.max(b) / a.min(b)); }
            }
        }
        self.indices.resize(count, 0);
        let mut start = 0;
        for g in &mut self.groups {
            let size = g.end;
            g.start = start;
            g.end = start;
            start += size;
        }
        // Scatter in emission order, independent of body slot and worker assignment.
        for (i, (_, eq)) in rows.iter_mut().enumerate() {
            if !eq.bilateral() { continue; }
            let g = &mut self.groups[self.group[root(&mut self.islands, eq)]];
            if g.joint_mass { eq.use_joint_pose_mass(); }
            self.indices[g.end] = i;
            g.end += 1;
        }
    }

    pub(super) fn iterate<const POSE: bool>(&mut self, rows: &mut Rows, vel: &mut [BodyVel]) {
        for g in &self.groups {
            if POSE && !g.pose { continue; }
            let indices = &self.indices[g.start..g.end];
            let limit = (indices.len() + 4).min(384);
            let used_cg = g.use_cg() && self.cg.rows::<POSE>(rows, indices, vel, limit);
            let (sweeps, omega) = g.sweeps(used_cg, POSE);
            for remaining in (0..sweeps).rev() {
                let omega = if remaining < 4 { 1.0 } else { omega };
                let mut error = 0.0f32;
                for &i in indices {
                    let eq = &mut rows[i].1;
                    let (residual, mass) = if POSE {
                        let Some(target) = eq.row.position_target else { continue };
                        let (mass, softness) = eq.pose_mass();
                        (target - eq.speed_packed(vel) - softness * eq.position_impulse, mass)
                    } else { (eq.residual_packed(vel), eq.mass) };
                    let delta = residual * mass * omega;
                    let impulse = if POSE { &mut eq.position_impulse } else { &mut eq.row.impulse };
                    if delta == 0.0 || !(*impulse + delta).is_finite() { continue; }
                    // No projection on an equality. Apply the increment itself so
                    // a large accumulated impulse cannot swallow a small update.
                    *impulse += delta;
                    if POSE { eq.apply_pose_packed(delta, vel); } else { eq.apply_packed(delta, vel); }
                    error = error.max(residual.abs());
                }
                if error <= 1e-5 { break; }
            }
        }
    }

    pub(super) fn pivots(&mut self, rows: &Rows, vel: &[BodyVel], corr: &mut [BodyVel]) {
        for g in &self.groups {
            if !g.pose { continue; }
            self.pins.clear();
            for &i in &self.indices[g.start..g.end] {
                if rows[i].1.row.pivot_start && let Some(pin) = Pin::new(&rows[i..], vel, corr) {
                    self.pins.push(pin);
                }
            }
            if self.pins.is_empty() { continue; }
            let used_cg = (g.use_cg() || self.pins.len() >= 24) && self.cg.pins(&mut self.pins, corr);
            let (sweeps, omega) = g.sweeps(used_cg, true);
            for remaining in (0..sweeps).rev() {
                let omega = if remaining < 4 { 1.0 } else { omega };
                let mut error = 0.0f32;
                for pin in &self.pins {
                    let [a, b] = pin.bodies;
                    let residual = pin.target - (corr[b].lin - corr[a].lin).truncate();
                    let delta = residual * omega;
                    if !delta.is_finite() { continue; }
                    if pin.share[0] != 0.0 { corr[a].lin += (delta * pin.share[0]).extend(0.0); }
                    if pin.share[1] != 0.0 { corr[b].lin += (delta * pin.share[1]).extend(0.0); }
                    error = error.max(residual.abs().max_element());
                }
                if error <= 1e-6 { break; }
            }
        }
    }
}

// With angular corrections fixed, a pivot has three independent translational
// rows. Their target uses the actual displacement of each arm over the step.
struct Pin {
    bodies: [usize; 2],
    target: Vec3,
    share: [f32; 2],
    weights: [f32; 2],
    mass: f32,
    local: [usize; 2],
}

impl Pin {
    fn new(rows: &Rows, vel: &[BodyVel], corr: &[BodyVel]) -> Option<Self> {
        let block = rows.first_chunk::<3>()?;
        let (first, x) = &block[0];
        let bodies = x.row.bodies;
        if !block.iter().zip([Vec3::X, Vec3::Y, Vec3::Z]).enumerate().all(|(i, ((source, eq), axis))|
            *source == *first + i && eq.row.bodies == bodies && eq.row.mechanism == x.row.mechanism
            && eq.bilateral() && eq.row.position_target.is_some() && eq.row.jacobian[1].linear == axis) { return None; }
        let pin = [&block[0].1, &block[1].1, &block[2].1];
        let speed = |side: usize| {
            if !x.mobile[side] { return Vec3::ZERO; }
            let [jx, jy, jz] = pin.map(|eq| eq.row.jacobian[side].angular);
            let lever = Vec3::new(jy.z, jz.x, jx.y);
            let arm = if side == 0 { -lever } else { lever };
            let b = bodies[side];
            let rotation = Quat::from_scaled_axis((vel[b].spin + corr[b].spin).truncate() * x.dt);
            vel[b].lin.truncate() + (rotation * arm - arm) / x.dt
        };
        let target = Vec3::from_array(pin.map(|eq| eq.row.target + eq.row.position_target.unwrap()
            - (eq.softness * eq.row.impulse + eq.pose_softness() * eq.position_impulse))) - (speed(1) - speed(0));
        let weights = [0, 1].map(|side| x.pose_response(side).linear.x);
        let denominator = weights[1] - weights[0];
        (denominator > 0.0).then(|| Self { bodies, target, share: weights.map(|w| w / denominator), weights, mass: denominator.recip(), local: [0; 2] })
    }
}
