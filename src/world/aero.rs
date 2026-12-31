//! Experimental airflow in free flight. Each part sees uniform wind and takes quadratic drag at its centre.
//! We choose a unit drag coefficient for all shapes. Parts contribute independently, with no lift or shielding.
//! Archimedes' force acts through the centre of displaced volume.

use glam::{Mat3, Vec3};
use super::gravity::in_kinds::MASS_MIN_SIZE;

// Compatibility for callers sampling the projected fraction of a flat plate at tenths of the incidence cosine.
#[doc(hidden)]
pub const PLATE_C: [f32; 11] = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];

#[doc(hidden)]
pub fn plate_c(s: f32) -> f32 { s.clamp(0.0, 1.0) }

#[derive(Clone, Debug, Default)]
#[doc(hidden)]
pub struct Faces {
    centre: Vec3,
    rot: Mat3,
    areas: Vec3,
    /// Kept for callers inspecting the surface. Every face is fully exposed.
    #[doc(hidden)]
    pub shield: [f32; 12],
}

#[derive(Clone, Copy, Debug)]
struct Ball { centre: Vec3, area: f32 }

/// Part centres are relative to the installed assembly's centre of mass.
#[derive(Clone, Debug, Default)]
pub struct AeroBody {
    #[doc(hidden)]
    pub parts: Vec<Faces>,
    balls: Vec<Ball>,
    volume: f32,
    moment: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Air { pub density: f32, pub wind: Vec3 }

impl Air {
    /// Exponential interpolation between the Workspace.AirDensity reference points
    /// (ground density below zero, 5% at 100,000 studs).
    pub fn density_at(&self, y: f32) -> f32 {
        self.density * (-y.max(0.0) * (20.0f32.ln() / 100000.0)).exp()
    }

    pub fn wind_at(&self, _y: f32) -> Vec3 { self.wind }
}

impl AeroBody {
    pub fn is_empty(&self) -> bool { self.parts.is_empty() && self.balls.is_empty() && self.volume == 0.0 }

    /// The box supplies the silhouette. The volume scale accounts for shapes that only fill part of it.
    pub fn add_box(&mut self, pos: Vec3, rot: Mat3, half: Vec3, forces: bool, volume_scale: f32) {
        if !forces { return; }
        let size = (half * 2.0).max(Vec3::splat(MASS_MIN_SIZE));
        let areas = Vec3::new(size.y * size.z, size.z * size.x, size.x * size.y);
        self.add_volume(pos, size.x * size.y * size.z * volume_scale);
        self.parts.push(Faces { centre: pos, rot, areas, shield: [1.0; 12] });
    }

    pub fn add_ball(&mut self, pos: Vec3, diameter: f32, forces: bool) {
        if !forces { return; }
        let r = diameter.max(MASS_MIN_SIZE) * 0.5;
        let area = std::f32::consts::PI * r * r;
        self.add_volume(pos, (4.0 / 3.0) * area * r);
        self.balls.push(Ball { centre: pos, area });
    }

    fn add_volume(&mut self, pos: Vec3, volume: f32) {
        self.volume += volume;
        self.moment += pos * volume;
    }

    /// World force and torque about the centre of mass. For a box, A projected times speed is
    /// the sum of one face area per axis times the absolute normal speed. This also covers zero flow.
    pub fn evaluate(&self, rot: Mat3, v: Vec3, w: Vec3, wind: Vec3, rho: f32) -> (Vec3, Vec3) {
        let (mut force, mut torque) = (Vec3::ZERO, Vec3::ZERO);
        let mut drag = |arm: Vec3, flow: Vec3, area_speed: f32| {
            let f = flow * (-0.5 * rho * area_speed);
            force += f;
            torque += arm.cross(f);
        };
        for part in &self.parts {
            let arm = rot * part.centre;
            let flow = v - wind + w.cross(arm);
            let local = (rot * part.rot).transpose() * flow;
            drag(arm, flow, part.areas.dot(local.abs()));
        }
        for ball in &self.balls {
            let arm = rot * ball.centre;
            let flow = v - wind + w.cross(arm);
            drag(arm, flow, ball.area * flow.length());
        }
        (force, torque)
    }

    /// The first moment gives the torque directly, including for an empty body.
    pub fn buoyancy(&self, rot: Mat3, g: Vec3, rho: f32) -> (Vec3, Vec3) {
        let per_volume = g * -rho;
        (per_volume * self.volume, (rot * self.moment).cross(per_volume))
    }

    // Compatibility with callers that prepare or query shielding. Every part sees the same air.
    pub fn finish(&mut self) {}
    pub fn is_shielded(&self) -> bool { false }
    pub fn shield_loss(&self, _rot: Mat3, _v: Vec3, _w: Vec3, _wind: Vec3, _rho: f32) -> (Vec3, Vec3) {
        (Vec3::ZERO, Vec3::ZERO)
    }
    pub fn evaluate_unshielded(&self, rot: Mat3, v: Vec3, w: Vec3, wind: Vec3, rho: f32) -> (Vec3, Vec3) {
        self.evaluate(rot, v, w, wind, rho)
    }
}

#[derive(Clone, Copy)]
pub struct Flight<'a> {
    pub body: &'a AeroBody,
    pub air: Air,
    /// World rotation and centre of mass of the body when the flight started.
    pub start_rot: Mat3,
    pub start_centre: Vec3,
    pub mass: f32,
    /// Retained for compatibility. Parts always contribute independently.
    pub shield: bool,
}

pub fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_AERO, &ON, |value| value != Some("0"))
}
