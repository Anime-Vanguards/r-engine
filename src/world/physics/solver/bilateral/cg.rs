//! Matrix-free conjugate gradients for unbounded rows. Each product scatters
//! search impulses to the bodies, then reads the resulting constraint speeds.
use super::{BodyVel, Pin, Rows};
use crate::world::physics::rows::Jacobian;
use glam::DVec3;
use std::ops::{Add, Mul, Sub};

#[derive(Default)]
pub(super) struct Scratch {
    terms: Vec<Term>,
    state: Vec<Step<f64>>,
    pins: Vec<Step<DVec3>>,
    motion: Vec<Motion>,
    map: Vec<usize>,
}

#[derive(Default, Clone, Copy)]
struct Motion {
    linear: DVec3,
    angular: DVec3,
}

struct Term {
    row: usize,
    bodies: [usize; 2],
    axis: [Jacobian; 2],
    response: [Jacobian; 2],
    softness: f64,
}

struct Step<T> {
    mass: f64,
    residual: T,
    direction: T,
    product: T,
    delta: T,
}

impl<T: Copy + Default + Mul<f64, Output = T>> Step<T> {
    fn new(residual: T, mass: f64) -> Self {
        Self { mass, residual, direction: residual * mass, product: T::default(), delta: T::default() }
    }
}

// Jacobi preconditioning uses the same inverse diagonal as each scalar sweep.
// Keep all changes local until the iteration finishes. Inconsistent redundant
// rows or a loss of positive curvature leave the ordinary sweeps in control.
fn solve<T>(steps: &mut [Step<T>], limit: usize, tolerance: f64, dot: impl Fn(T, T) -> f64,
    mut multiply: impl FnMut(&mut [Step<T>])) -> bool
where T: Copy + Add<Output = T> + Sub<Output = T> + Mul<f64, Output = T> {
    let mut norm = 0.0;
    let mut scale = 0.0;
    for s in &*steps {
        norm += dot(s.residual, s.direction);
        scale += s.mass;
    }
    let initial = norm;
    let threshold = tolerance * tolerance * scale;
    if norm <= threshold { return true; }
    for _ in 0..limit {
        multiply(steps);
        let curvature: f64 = steps.iter().map(|s| dot(s.direction, s.product)).sum();
        if !curvature.is_finite() || curvature <= norm * 1e-12 { return false; }
        let alpha = norm / curvature;
        let mut next = 0.0;
        for s in &mut *steps {
            s.delta = s.delta + s.direction * alpha;
            s.residual = s.residual - s.product * alpha;
            next += s.mass * dot(s.residual, s.residual);
        }
        if !next.is_finite() || next > initial * 1e8 { return false; }
        if next <= threshold { return true; }
        let beta = next / norm;
        for s in &mut *steps {
            s.direction = s.residual * s.mass + s.direction * beta;
        }
        norm = next;
    }
    norm < initial
}

impl Scratch {
    fn begin(&mut self, n: usize) {
        self.map.resize(n, usize::MAX);
        self.motion.clear();
    }

    fn local(&mut self, id: usize) -> usize {
        let slot = &mut self.map[id];
        if *slot == usize::MAX {
            *slot = self.motion.len();
            self.motion.push(Motion::default());
        }
        *slot
    }

    pub(super) fn rows<const POSE: bool>(&mut self, rows: &mut Rows, indices: &[usize], vel: &mut [BodyVel], limit: usize) -> bool {
        self.begin(vel.len());
        self.terms.clear();
        self.state.clear();
        for &i in indices {
            let eq = &rows[i].1;
            let (r, mass, softness, response) = if POSE {
                let Some(target) = eq.row.position_target else { continue };
                let (mass, soft) = eq.pose_mass();
                (target - eq.speed_packed(vel) - soft * eq.position_impulse, mass, soft, [eq.pose_response(0), eq.pose_response(1)])
            } else { (eq.residual_packed(vel), eq.mass, eq.softness, eq.response) };
            let bodies = eq.row.bodies.map(|id| self.local(id));
            self.terms.push(Term { row: i, bodies, axis: eq.row.jacobian, response, softness: softness.into() });
            self.state.push(Step::new(r.into(), mass.into()));
        }
        for t in &self.terms {
            for id in rows[t.row].1.row.bodies { self.map[id] = usize::MAX; }
        }
        let dv = &mut self.motion;
        let ok = solve(&mut self.state, limit, 1e-6, |a, b| a * b, |state| {
            dv.fill(Motion::default());
            for (s, t) in state.iter().zip(&self.terms) {
                for (id, j) in t.bodies.into_iter().zip(&t.response) {
                    dv[id].linear += j.linear.as_dvec3() * s.direction;
                    dv[id].angular += j.angular.as_dvec3() * s.direction;
                }
            }
            for (s, t) in state.iter_mut().zip(&self.terms) {
                let mut value = s.direction * t.softness;
                for (id, j) in t.bodies.into_iter().zip(&t.axis) {
                    value += j.linear.as_dvec3().dot(dv[id].linear) + j.angular.as_dvec3().dot(dv[id].angular);
                }
                s.product = value;
            }
        });
        if !ok || self.state.iter().zip(&self.terms).any(|(s, t)| {
            let eq = &rows[t.row].1;
            let old = if POSE { eq.position_impulse } else { eq.row.impulse };
            !(old + s.delta as f32).is_finite()
        }) { return false; }
        for (s, t) in self.state.iter().zip(&self.terms) {
            let eq = &mut rows[t.row].1;
            let delta = s.delta as f32;
            if POSE {
                eq.position_impulse += delta;
                eq.apply_pose_packed(delta, vel);
            } else {
                eq.row.impulse += delta;
                eq.apply_packed(delta, vel);
            }
        }
        true
    }

    pub(super) fn pins(&mut self, pins: &mut [Pin], corr: &mut [BodyVel]) -> bool {
        self.begin(corr.len());
        self.pins.clear();
        for pin in &mut *pins {
            let [a, b] = pin.bodies;
            let r = pin.target - (corr[b].lin - corr[a].lin).truncate();
            self.pins.push(Step::new(r.as_dvec3(), f64::from(pin.mass)));
            pin.local = pin.bodies.map(|id| self.local(id));
        }
        for pin in &*pins {
            for id in pin.bodies { self.map[id] = usize::MAX; }
        }
        let dv = &mut self.motion;
        let ok = solve(&mut self.pins, (pins.len() + 2).min(256), 1e-7, DVec3::dot, |state| {
            dv.fill(Motion::default());
            for (s, pin) in state.iter().zip(&*pins) {
                let [a, b] = pin.local;
                dv[a].linear += s.direction * f64::from(pin.weights[0]);
                dv[b].linear += s.direction * f64::from(pin.weights[1]);
            }
            for (s, pin) in state.iter_mut().zip(&*pins) {
                let [a, b] = pin.local;
                s.product = dv[b].linear - dv[a].linear;
            }
        });
        if !ok || self.pins.iter().any(|s| !s.delta.as_vec3().is_finite()) { return false; }
        for (pin, s) in pins.iter().zip(&self.pins) {
            for (id, w) in pin.bodies.into_iter().zip(pin.weights) {
                if w != 0.0 { corr[id].lin += (s.delta * f64::from(w)).as_vec3().extend(0.0); }
            }
        }
        true
    }
}
