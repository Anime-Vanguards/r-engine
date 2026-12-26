//! What the crate `solver` has of `world::physics`, which itself is in `engine`

use super::*;
use glam::Vec3;

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Substep {
    #[doc(hidden)]
    pub index: usize,
    #[doc(hidden)]
    pub dt: f32,
    #[doc(hidden)]
    pub gravity: Vec3,
}

impl Substep {
    #[doc(hidden)]
    #[inline]
    pub fn duration(self, clock: rows::Clock) -> Option<(usize, f32)> {
        clock.starting(self.index).map(|stride| (stride, self.dt * stride as f32))
    }

    #[doc(hidden)]
    #[inline]
    pub fn pair(self, bodies: &Bodies, ends: [body::BodyId; 2]) -> Option<(usize, f32)> {
        let [a, b] = ends;
        if bodies.inv_mass[a] == 0.0 { return self.duration(bodies.meta[b].clock()); }
        if bodies.inv_mass[b] == 0.0 { return self.duration(bodies.meta[a].clock()); }
        let a = self.duration(bodies.meta[a].clock())?;
        let b = self.duration(bodies.meta[b].clock())?;
        Some(if a.0 >= b.0 { a } else { b })
    }

}

#[derive(Clone, Copy)]
#[doc(hidden)]
pub enum FlightShape { Other, Ball, Cube { speed_cut: f32 }, WeldedBoxes { launch_cut: Vec3 } }

// On the measured cube sweeps the 60 Hz box retains half its volume at promotion,
// and the 120 Hz box retains one quarter. Each axis uses the side plus 0.6 stud.
#[doc(hidden)]
pub fn cube_stride(velocity: Vec3, cut: f32) -> usize {
    swept_box_stride(velocity, Vec3::splat(cut))
}

#[doc(hidden)]
pub fn swept_box_stride(velocity: Vec3, cut: Vec3) -> usize {
    let speed = velocity.abs();
    let overlap = |span: Vec3| {
        let fraction = (Vec3::ONE - speed / span).max(Vec3::ZERO);
        fraction.x * fraction.y * fraction.z
    };
    if overlap(2.0 * cut) > 0.5 { 4 } else if overlap(4.0 * cut) > 0.25 { 2 } else { 1 }
}

impl FlightShape {
    #[doc(hidden)]
    pub fn rate(self, velocity: Vec3, first: bool) -> Option<f32> {
        match self {
            // The speed bands apply with collisions disabled, including the distant winch-cadence driver.
            Self::Cube { speed_cut } => Some(240.0 / cube_stride(velocity, speed_cut) as f32),
            Self::WeldedBoxes { launch_cut } if first => Some(240.0 / swept_box_stride(velocity, launch_cut) as f32),
            Self::Ball if first && velocity == Vec3::ZERO => Some(60.0),
            _ => None,
        }
    }
}
