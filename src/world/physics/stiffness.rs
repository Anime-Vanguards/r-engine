use glam::{DMat3, Mat3, Vec3};
use super::{Substep, body::Bodies, rows::{BodyId, Row}};

#[derive(Default)]
#[doc(hidden)]
pub struct PointStiffness {
    #[doc(hidden)]
    pub load: Vec<DMat3>,
    original: Vec<(BodyId, Mat3)>,
}

impl PointStiffness {
    pub fn apply(&mut self, bodies: &mut Bodies, rows: &[Row], starts: &[usize], tick: Substep) {
        if starts.is_empty() { return; }
        for &start in starts {
            let Some([x, y, z]) = rows.get(start..).and_then(|tail| tail.first_chunk::<3>()) else { continue };
            let ends = x.bodies;
            if !x.pivot_start || ends[0] == ends[1] || !ends.iter().all(|&id| bodies.live(id) && !bodies.meta[id].held)
                || bodies.meta[ends[0]].world != bodies.meta[ends[1]].world || !ends.iter().any(|&id| bodies.meta[id].prepared) {
                continue;
            }
            if ![x, y, z].into_iter().zip([Vec3::X, Vec3::Y, Vec3::Z]).all(|(row, axis)| {
                row.bodies == ends && row.mechanism == x.mechanism && row.min_impulse == f32::NEG_INFINITY
                    && row.max_impulse == f32::INFINITY && row.target.is_finite() && row.impulse.is_finite()
                    && row.jacobian[0].linear == -axis && row.jacobian[1].linear == axis
                    && row.jacobian.iter().all(|j| j.angular.is_finite())
            }) { continue; }
            let Some((_, dt)) = tick.pair(bodies, ends) else { continue };
            let impulse = Vec3::new(x.impulse, y.impulse, z.impulse).as_dvec3();
            for (side, body) in ends.into_iter().enumerate() {
                if bodies.inv_mass[body] == 0.0 { continue; }
                // Row::point stores opposite Jacobian signs at the two ends. These
                // components of r × axis recover the signed arm for the same impulse.
                let arm = Vec3::new(y.jacobian[side].angular.z, z.jacobian[side].angular.x,
                    x.jacobian[side].angular.y).as_dvec3();
                let tension = arm.dot(impulse) * f64::from(dt);
                if !tension.is_finite() || tension <= 0.0 { continue; }
                if self.load.len() <= body { self.load.resize(body + 1, DMat3::ZERO); }
                if self.load[body] == DMat3::ZERO { self.original.push((body, bodies.inv_inertia[body])); }
                let unit = arm.normalize();
                let axial = DMat3::from_cols(unit * unit.x, unit * unit.y, unit * unit.z);
                self.load[body] += (DMat3::IDENTITY - axial) * tension;
            }
        }
        // Studio 0.747, phase-matched chain-100 and hundred-link-chain: preceding
        // tensile load took peak position errors from 92.973/98.431 to 2.370/2.263
        // studs. Use the implicit transverse response for both velocity and pose.
        for &(body, initial) in &self.original {
            let load = std::mem::replace(&mut self.load[body], DMat3::ZERO);
            let inverse_inertia = initial.as_dmat3();
            let transform = (DMat3::IDENTITY + inverse_inertia * load).inverse();
            let response = transform * inverse_inertia;
            let effective = ((response + response.transpose()) * 0.5).as_mat3();
            let spin = (transform * bodies.velocity.spin[body].as_dvec3()).as_vec3();
            if effective.is_finite() && spin.is_finite() {
                bodies.inv_inertia[body] = effective;
                bodies.velocity.spin[body] = spin;
            }
        }
    }

    pub fn restore_inertia(&mut self, bodies: &mut Bodies) {
        for (body, initial) in self.original.drain(..) { bodies.inv_inertia[body] = initial; }
    }
}
