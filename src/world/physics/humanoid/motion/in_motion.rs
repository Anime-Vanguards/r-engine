//! What the crate `motion` has of `world::physics::humanoid::motion`, which itself is in `kinds`

use super::*;
use glam::Vec3;
use super::super::WalkInput;

/// standing-dimensions: either R6 leg can set the height. The R15 fixture's leg lengths
/// did not affect clearance; its positive HipHeight was measured for roots 1–4 studs tall.
#[doc(hidden)]
pub fn clearance(root_height: f32, hip: f32, legs: [f32; 2]) -> f32 {
    root_height * 0.5 + legs[0].max(legs[1]) + hip
}

// traction-inertia: the measured coefficient was unchanged at all three
// Workspace gravities. Traction always uses the standard gravitational scale.
const TRACTION_GRAVITY: f32 = 196.2;

pub(crate) fn traction(friction: f32, mass: f32) -> f32 { friction * mass * TRACTION_GRAVITY }

pub(crate) fn turn_decay(dt: f32) -> [f32; 2] {
    [dt, 2.0 * dt].map(crate::world::gravity::physical_spin_damping)
}

/// Below this the spin of a character on its own ends, in rad/s, so that one that stands is at rest (Studio's goes on, by less than 1e-8 rad
/// of turn). One held by a mover or a constraint, or in one assembly with
/// another that stands or walks too, keeps braking.
pub(crate) const LEAST_SPIN: f32 = 1e-6;

/// What a tick leaves of the spin about the vertical of a character that faces nowhere: it brakes by 100 of it a second, whatever it is
/// (measured from 0.001 to 100 rad/s).
pub(crate) fn braked_spin(spin: f32, dt: f32, decay: f32) -> f32 {
    decay * spin - 100.0 * spin * dt
}

#[doc(hidden)]
pub fn touchdown_speed(error: f32, relative: f32, dt: f32) -> f32 {
    relative + spring_acceleration(error, relative).max(-150.0 * relative) * dt
}

/// height-down: on a retained floor, dropping the setting pulled both supported rigs
/// down. At zero gravity the terminal speeds were -10.909 for T=4 and -8.1818 for T=3.
pub(crate) fn lowering_speed(error: f32, velocity: f32, target: f32, gravity: f32, dt: f32) -> f32 {
    let acceleration = spring_acceleration(error.max(-0.1 * target), velocity);
    velocity + acceleration.min(-gravity) * dt
}

/// support-return-boundary and velocity-rounding: compare accelerations before
/// integrating. At 6.923079013824463 stud/s the spring equalled the stopping
/// acceleration at five masses. Multiplying the velocity by 240 changes the tie.
pub(crate) fn pulls_down(error: f32, velocity: f32, target: f32, dt: f32) -> bool {
    spring_acceleration(error.max(-0.1 * target), velocity) <= -(velocity / dt)
}

/// walking and jump-arc/air-stop: the small-error velocity gain is 0.625 at 240 Hz.
/// Saturated air braking is 143 studs/s²; the floor limit varies with contact friction.
#[doc(hidden)]
pub fn drive_speed(current: Vec3, target: Vec3, acceleration: f32, dt: f32) -> Vec3 {
    current + drive_change(target - current, Vec3::ZERO, acceleration, dt)
}

/// What the feet give toward a speed `error` away, and against the velocity a BodyForce gives in the same tick: no more than their grip
/// has for both together. (A place file can hold a negative friction: no grip, not one that pushes away.)
pub(crate) fn drive_change(error: Vec3, body_force: Vec3, acceleration: f32, dt: f32) -> Vec3 {
    (error * (150.0 * dt).min(1.0) - body_force).clamp_length_max((acceleration * dt).max(0.0))
}

/// How far below its height (in studs) a pushed character still gets two ticks at once: a VectorForce of 2.2 weights down holds it 0.19
/// below in pairs, from 2.5 on it goes tick by tick once it is 0.20 to 0.21 down, and 10 weights hold it at 0.65, not the 0.85 of pairs
/// (Studio 0.751, tools/parity/probes/studio_character_movers.luau). A fit at one standing height, 3 studs, and one mass, 11.9.
pub(crate) const PAIRED_SAG: f32 = 0.2;

/// The velocity change a Humanoid gives in each of two ticks while a mover acts on its character (mod.rs `held`): the mean of the two
/// it would give one after the other from `start` alone, the height (`lift` below the standing one, none off the floor) held. Above the
/// standing height a tick either pulls ([`pulls_down`]) or lets it fall, below it never pulls. `body_force` is the velocity its
/// BodyForces and BodyThrusts give it in a tick: the Humanoid counts those as it does gravity, so its own change takes them off, sideways
/// as far as its grip goes, and it always pulls where they outdo gravity. The other movers it doesn't count.
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn pushed_change(start: Vec3, flat: Vec3, acceleration: f32, lift: Option<f32>, clearance: f32, gravity: f32, body_force: Vec3, ticks: u8, dt: f32) -> Pushed {
    let (mut velocity, mut supports) = (start, false);
    let weight = gravity - body_force.y / dt;
    for _ in 0..ticks {
        let planar = velocity.with_y(0.0);
        let planar = planar + drive_change(flat - planar, body_force.with_y(0.0), acceleration, dt);
        let falls = velocity.y - weight * dt;
        let y = match lift {
            Some(lift) if lift >= -SUPPORT_SLOP => support_speed(lift, velocity.y, dt).max(velocity.y - weight.max(0.0) * dt),
            Some(lift) if weight < 0.0 || pulls_down(lift, velocity.y, clearance, dt) => lowering_speed(lift, velocity.y, clearance, weight, dt),
            _ => falls,
        };
        supports |= y != falls;
        velocity = planar.with_y(y - body_force.y);
    }
    Pushed { change: (velocity - start) / f32::from(ticks) + body_force, supports }
}

#[doc(hidden)]
pub const AIR_ACCELERATION: f32 = 143.0;

/// upright-response: both rigs corrected pitch and roll at 240 Hz. An 8-degree
/// pitch from rest gave -5.770809 rad/s on the floor and -4.663697 in freefall
/// after four ticks. In upright-diagonal, an isotropic rig spinning at 80 rad/s
/// about (X+Z)/sqrt(2) slowed to 13.28632 in four air ticks. The limit is on
/// angular acceleration magnitude. Truss trials measured the ground stiffness.
pub(crate) fn upright_speed(tilt: Vec3, spin: Vec3, supported: bool, dt: f32, decay: f32) -> Vec3 {
    let stiffness = if supported { 7000.0 } else { 5000.0 };
    let spin = Vec3::new(spin.x, 0.0, spin.z);
    let acceleration = (tilt * stiffness - spin * 100.0).clamp_length_max(4000.0);
    spin * decay + acceleration * dt
}

/// slopes-steps: at 15, 30, 40 and 45 degrees the uphill speed along the surface
/// was WalkSpeed, leaving WalkSpeed * cos(incline) horizontally. The limit includes equality.
#[doc(hidden)]
pub fn walk_velocity(walk: WalkInput, speed: f32, normal: Vec3, slope_cos: f32) -> Vec3 {
    let flat = walk.scaled().with_y(0.0);
    if normal.y <= 0.0 || flat == Vec3::ZERO { return Vec3::ZERO; }
    if normal == Vec3::Y { return walk.velocity(speed).with_y(0.0); }
    let rise = -flat.dot(normal);
    if normal.y < slope_cos - f32::EPSILON && rise > 0.0 {
        // Remove the uphill component while preserving lateral movement.
        let across = Vec3::Y.cross(normal).normalize_or_zero();
        return across * flat.dot(across) * speed;
    }
    Vec3::new(flat.x, rise / normal.y, flat.z).normalize_or_zero() * (speed * flat.length().min(1.0))
}

/// jump-arc and jump-gravity: the default power launches at 53, and height mode
/// follows sqrt(2gh). Gravity resumes on subsequent substeps.
#[doc(hidden)]
pub fn launch_speed(power_mode: bool, setting: f32, gravity: f32) -> f32 {
    if power_mode { setting.max(0.0) * 1.06 } else { (2.0 * gravity.max(0.0) * setting.max(0.0)).sqrt() }
}

/// Sleep clears the velocity of a settled body here. After a landing Studio keeps the spring rising against one float
/// step of height error, its displacement lost to rounding. At root Y 203, 503 and 1003 that gives 0.000416, 0.000832
/// and 0.001665 studs/s (Studio 0.751, studio_jump_landed, client and server). Solve for zero spring acceleration.
pub(in crate::world::physics::humanoid) fn settled_rise(y: f32) -> f32 {
    spring_acceleration(y.next_up() - y, 0.0) / -spring_acceleration(0.0, 1.0)
}

/// Recover a write that stays within one float step of rest. Farther away, the actual motion of
/// the rider and its floor takes over. The force, weight and impulse each round to f32.
/// (Studio 0.751, api_jump_floor_ticks, api_jump_floor_return and api_jump_floor_varied.)
pub(in crate::world::physics::humanoid) fn rise_after_write(y: f32, mut speed: f32, ticks: usize, mass: f32, gravity: f32, dt: f32) -> Option<f32> {
    let unit = y.next_up() - y;
    let mut offset = 0.0;
    // At 240 Hz the difference in speed at a fixed height shrinks by 13/24 per tick.
    // Bound the work even when the last write was many frames ago.
    for _ in 0..ticks.min(32) {
        let force = mass * (spring_acceleration(unit - offset, speed) + gravity) - mass * gravity;
        let next = speed + force * dt * mass.recip();
        let delta = (y + next * dt) - y;
        offset += delta;
        if offset.abs() > unit { return None; }
        if next == speed && delta == 0.0 { break; }
        speed = next;
    }
    Some(speed)
}

/// Whether Studio's launch from vertical speed `v` ends below `launch`, by the rounding of its floats alone. The force that gives the
/// launch speed in one tick against gravity, and the speed it makes, worked out in this order in f32, give all 169 pairs of launch
/// speed and mass recorded from exact rest (66 of them short), and the end speed of each to the last digit. A shortfall of one step
/// under 16 studs/s (0.00000095) counts as none. It gives 306 of 306 jumps from a small speed too, left from a landing or written, but
/// only with the mass to its last digit: 11.900001, not 11.9.
/// (Studio 0.751, a play test's server and client: tools/parity/probes/studio_jump_values.luau, studio_jump_rest.luau)
#[doc(hidden)]
pub fn launch_falls_short(launch: f32, v: f32, mass: f32, gravity: f32, dt: f32) -> bool {
    let force = mass * ((launch - v) / dt + gravity) - mass * gravity;
    launch - (v + force * dt * mass.recip()) > 0.000001
}
