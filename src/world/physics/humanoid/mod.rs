//! The legacy Humanoid supplies inputs and owns events before Stepped. This source
//! reads those inputs after PreSimulation and applies impulses to the same bodies as contacts.
#[doc(hidden)]
pub mod activity {
    pub use r_engine_engine::world::physics::humanoid::activity::*;
}
pub(crate) mod auto_jump;
#[doc(hidden)]
pub mod floor {
    pub use crate::movement::world::physics::humanoid::floor::*;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::world::physics::humanoid::floor::in_kinds::{Sensor, Surface, WalkPlane};
}
#[doc(hidden)]
pub mod climb {
    pub use crate::movement::world::physics::humanoid::climb::*;
}
#[doc(hidden)]
pub mod motion {
    pub use r_engine_kinds::world::physics::humanoid::motion::*;
    #[doc(hidden)]
    pub mod in_motion;
    pub use crate::movement::world::physics::humanoid::motion::in_services;
    pub use crate::world::physics::humanoid::motion::in_motion::{clearance, touchdown_speed, drive_speed, pushed_change, AIR_ACCELERATION, walk_velocity, launch_speed, launch_falls_short};
    #[allow(unused_imports)]
    pub(crate) use crate::world::physics::humanoid::motion::in_motion::{traction, turn_decay, braked_spin, LEAST_SPIN, lowering_speed, drive_change, pulls_down, upright_speed, PAIRED_SAG};
    #[allow(unused_imports)]
    pub(crate) use crate::movement::world::physics::humanoid::motion::in_services::{SUPPORT_SLOP, REST_SPEED};
}
pub(in crate::world) mod ragdoll;
#[doc(hidden)]
pub mod scale;
#[doc(hidden)]
pub mod seat;
#[doc(hidden)]
pub mod steady {
    pub use r_engine_kinds::world::physics::humanoid::steady::*;
    #[doc(hidden)]
    pub mod in_motion;
    pub use crate::movement::world::physics::humanoid::steady::in_services;
    #[allow(unused_imports)]
    pub(crate) use crate::movement::world::physics::humanoid::steady::in_services::end_position;
    #[allow(unused_imports)]
    pub(crate) use crate::world::physics::humanoid::steady::in_motion::after_substep;
    #[allow(unused_imports)]
    pub(crate) use r_engine_solver::world::physics::body::Bodies;
}
pub(in crate::world) mod swim;
#[doc(hidden)]
pub mod walk;
#[doc(hidden)]
pub mod translation {
    pub use r_engine_engine::world::physics::humanoid::translation::*;
    #[doc(hidden)]
    pub mod in_motion;
    pub use crate::movement::world::physics::humanoid::translation::in_services;
    #[allow(unused_imports)]
    pub(crate) use crate::world::physics::humanoid::translation::in_motion::{enabled, completed};
    pub use crate::movement::world::physics::humanoid::translation::in_services::GroupsInServices;
    #[allow(unused_imports)]
    pub(crate) use r_engine_solver::world::physics::body::BodyId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::in_engine::State;
}

use std::{cell::RefCell, rc::Rc};
use glam::Vec3;
use crate::{Engine, InstanceId, NameId, Reflection, State, instance, reflection::EnumItemId, value::Value};
use crate::world::{frame, humanoid as state_machine, joints, parts};
use super::rows::{self, BodyId, Jacobian, Row, Step};
use super::collide::Pose;
use floor::{Footprint, Sensor, Surface};
use state_machine::{CLIMBING, DEAD, FREEFALL, JUMPING, LANDED, RUNNING, SWIMMING};

#[doc(hidden)]
pub use r_engine_kinds::world::physics::humanoid::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::world::physics::humanoid::in_engine;
#[doc(hidden)]
pub use crate::movement::world::physics::humanoid::in_services;
pub(crate) mod in_motion;
use in_kinds::{Names, material_reach};
#[doc(hidden)]
pub use in_kinds::{Drive, Feedback, WalkInput};
pub(crate) use in_engine::Handle;
#[doc(hidden)]
pub use in_engine::{Controllers, Rig};
pub(crate) use in_services::Input;
use crate::world::physics::humanoid::in_services::DriveInServices as _;
use crate::world::physics::humanoid::in_services::RigInServices as _;
use crate::world::physics::humanoid::translation::in_services::GroupsInServices as _;
use crate::world::physics::terrain::in_motion::GroundInMotion as _;

/// What other sources' rows do to a body ([`Motors::acted`])
#[derive(Clone, Copy, Default)]
struct Acted {
    /// The impulse of its BodyForces and BodyThrusts
    body_force: Vec3,
    /// Whether a constraint is solved on it: not the legacy movers, and not a force of its own size, as a VectorForce's
    solved: bool,
    /// Whether anything but a force of 0 is among them
    pushed: bool,
}

/// The walk of one of several Humanoids in one assembly ([`share_walk`])
struct Walk {
    body: BodyId,
    /// Its root part, and its turn among those of its assembly: that part's place, then its own among its siblings ([`take_turns`])
    part: InstanceId,
    turn: (u32, u32),
    /// Its two planar rows, the first of them
    row: usize,
    /// How far the velocity of the assembly's root part is from the walk
    error: Vec3,
    /// The velocity the assembly's BodyForces give it in the tick, as far as this one's feet hold against them
    body_force: Vec3,
    acceleration: f32,
}

struct Motors {
    controls: Handle,
    supports: Vec<(BodyId, BodyId)>,
    redundant: Vec<(usize, BodyId)>,
    // Count only bodies used by this emission. Slots outside the current generation
    // belong to an earlier step, including sleeping mechanisms and destroyed parts.
    uses: Vec<(u64, u8)>,
    // The bodies an earlier source's rows act on this emission (a mover's, a constraint's), by generation. One a row only refers to
    // (its Jacobian zero: Attachment1's body where the reaction is off) is not.
    acted: Vec<(u64, Acted)>,
    walks: Vec<Walk>,
    reflection: std::sync::Arc<Reflection>,
    generation: u64,
}

fn count_drive(uses: &mut Vec<(u64, u8)>, generation: u64, body: BodyId) {
    if uses.len() <= body { uses.resize(body + 1, (0, 0)); }
    let (stamp, count) = &mut uses[body];
    if *stamp == generation { *count = 2; } else { (*stamp, *count) = (generation, 1); }
}

impl rows::Source for Motors {
    fn active(&self) -> bool {
        self.controls.borrow().activity.active()
    }

    fn bodies_changed(&mut self, step: &Step<'_>, changes: &[rows::BodyChange]) {
        self.controls.borrow_mut().bodies_changed(step, changes);
    }

    fn connections(&mut self, step: &Step<'_>, out: &mut Vec<rows::Connection>) {
        let mut controls = self.controls.borrow_mut();
        controls.bind(step);
        let Controllers { activity, slots, rigs, walkers, .. } = &mut *controls;
        for id in &activity.awake {
            let r = &mut rigs[slots[id.index as usize]];
            r.first_observation = None;
            let saved = r.binding.body.and_then(|body| walkers.mixed.floor(body).map(|floor| [body, floor]));
            if let Some(bodies) = saved && !walkers.check {
                // Preserve both the registration order and the ordinary floor connection's clock.
                r.parts_frame = Some(step.state.sched.frame);
                out.push(rows::Connection { owner: *id, bodies });
                continue;
            }
            let Some(body) = r.binding.body.filter(|&b| step.awake(b)) else { continue };
            if !r.drive.driven() { continue; }
            let Some(pose) = step.part_pose(r.drive.root) else { continue };
            r.parts_frame = Some(step.state.sched.frame);
            let (observation, ladder) = r.observe(step, body, pose);
            r.first_observation = Some((observation, ladder));
            let floor = observation.floor.filter(|s| {
                if r.launch_pending || r.drive.state == JUMPING || !r.drive.can_support { return false; }
                let (linear, spin) = step.velocities(s.body);
                let floor_v = linear + spin.cross(s.point - step.centre(s.body));
                let v = step.drive_velocities(body).0.y - floor_v.y;
                let fall = (r.drive.gravity * step.frame_dt - v).max(0.0) * step.frame_dt;
                let gap = pose.pos.y - s.height;
                gap <= r.drive.clearance + fall + motion::SUPPORT_SLOP || r.lowering == Some(s.part)
                    || r.drive.state == RUNNING && gap <= r.drive.material_reach(r.in_range)
            });
            let partner = ladder.filter(|_| r.drive.state == CLIMBING).map(|l| l.body)
                .or_else(|| floor.map(|s| s.body)).unwrap_or(body);
            if walkers.check { walkers.mixed.expect(*id, saved.unwrap_or([body, partner])); }
            out.push(rows::Connection { owner: *id, bodies: [body, partner] });
        }
    }

    fn emit(&mut self, step: &Step<'_>, rows: &mut Vec<Row>) {
        self.supports.clear();
        self.redundant.clear();
        self.walks.clear();
        self.generation += 1;
        let start = rows.len();
        let mut controls = self.controls.borrow_mut();
        controls.bind(step);
        let Controllers { names, rigs, slots, activity, changed, steady, translation, walkers, pushes, landings, .. } = &mut *controls;
        let mut last = (None, None);
        for row in rows.iter() {
            // (the solver leaves such a row out, a BodyThrust's whose Location is not a number: it pushes nobody, where Studio's sends the
            // character to a place that is no number and kills it)
            if !row.valid() { continue; }
            if row.mechanism != last.0 { last = (row.mechanism, row.mechanism.and_then(|id| step.state.dom.get(id)).map(|i| i.class)); }
            let force = row.min_impulse == row.max_impulse;
            let body_force = force && last.1.is_some_and(|class| class == names.body_force || class == names.body_thrust);
            let solved = !force && last.1.is_some_and(|class| !names.body_movers.contains(&class));
            for (body, end) in row.bodies.into_iter().zip(&row.jacobian) {
                if end.linear == Vec3::ZERO && end.angular == Vec3::ZERO { continue; }
                if self.acted.len() <= body { self.acted.resize(body + 1, (0, Acted::default())); }
                if self.acted[body].0 != self.generation { self.acted[body] = (self.generation, Acted::default()); }
                let acted = &mut self.acted[body].1;
                if body_force { acted.body_force += end.linear * row.max_impulse; }
                acted.solved |= solved;
                acted.pushed |= !force || row.max_impulse != 0.0;
            }
        }
        let trial = translation.enabled && translation.prepare(step, activity, slots, rigs);
        let first = steady.first_emission(step.state.sched.frame);
        let decay = motion::turn_decay(step.dt);
        for id in &activity.awake {
            let index = slots[id.index as usize];
            let Some(body) = rigs[index].binding.body else { continue };
            // Whether another Humanoid walks this assembly with it (`share_walk`)
            let riders = &activity.by_body[body].ids;
            let sharing = riders.len() > 1 && rigs[index].walks() && riders.iter().any(|other| other != id && rigs[slots[other.index as usize]].walks());
            let r = &mut rigs[index];
            if !step.awake(body) || !walkers.check && walkers.mixed.floor(body).is_some() {
                // A direct motor still counts as a drive and a support in emission
                // order. Redundancy indices exist only for rows in the solver buffer.
                if let Some(floor) = walkers.mixed.floor(body).or_else(|| walkers.slices.floor(index)) {
                    count_drive(&mut self.uses, self.generation, body);
                    self.supports.push((body, floor));
                }
                continue;
            }
            if r.drive.driven() && !step.cadence(body).first_slice { continue; }
            let first_row = rows.len();
            count_drive(&mut self.uses, self.generation, body);
            let Some(pose) = step.part_pose(r.drive.root) else { continue };
            let drive = r.drive;
            let (v, spin) = step.velocities(body);
            let incoming = step.incoming_impulse(body);
            // A BodyVelocity, LinearVelocity, AlignPosition or VectorForce lifts a standing character at once and pushes a walking one
            // along, and an AlignOrientation turns it whatever AutoRotate says: the Humanoid's own forces are the ones it would use
            // alone, and the mover's come on top (Studio 0.751, a play test's client and server alike:
            // tools/parity/probes/studio_character_movers.luau).
            let acted = self.acted.get(body).filter(|a| a.0 == self.generation).map(|a| a.1);
            let fixed = incoming.is_some() || acted.is_some();
            let (drive_v, drive_spin) = if incoming.is_some() { step.drive_velocities(body) } else { (v, spin) };
            let reach = drive.material_reach(true).max(drive.clearance);
            r.parts_frame = Some(step.state.sched.frame);
            let verify = walkers.check && r.first_observation.is_some() && r.material_frame == Some(step.state.sched.frame);
            let (observation, ladder) = r.first_observation.take().unwrap_or_else(|| r.observe(step, body, pose));
            // slopes-steps: at each pavement/ramp crossing the same blend
            // drove every tick in the frame, including after a ray crossed the seam.
            if r.material_frame != Some(step.state.sched.frame) { r.walk_plane = observation.walk_plane; }
            if verify {
                let (expected, climb) = r.observe(step, body, pose);
                let bits = |s: floor::Surface| (s.body, s.part, s.point.to_array().map(f32::to_bits), s.height.to_bits(),
                    s.normal.to_array().map(f32::to_bits), s.friction.to_bits(), s.material);
                assert_eq!(observation.floor.map(bits), expected.floor.map(bits));
                assert_eq!(observation.clear, expected.clear);
                assert_eq!(observation.flat_margin.to_bits(), expected.flat_margin.to_bits());
                assert_eq!(ladder.is_some(), climb.is_some());
                assert_eq!(observation.wall_floor.map(f32::to_bits), expected.wall_floor.map(f32::to_bits));
                assert_eq!(observation.possible_ladder, expected.possible_ladder);
                assert_eq!(observation.walk_plane.is_some(), expected.walk_plane.is_some());
            }
            let (support_y, walk_pairs) = if translation.enabled && let Some(track) = translation.rider(index) {
                track.sample(step, body, r, trial.then_some(observation), pose, v)
            } else { (pose.pos.y, None) };
            if translation.rider(index).is_some_and(|track| track.pairing()) { translation.paired(step.fine_tick()); }
            let isolated_floor = walk_pairs.is_some();
            let floor = observation.floor.filter(|_| drive.state != DEAD);
            r.feedback.ladder = ladder.is_some();
            let walk_plane = r.walk_plane.filter(|_| drive.state == RUNNING && floor.is_some_and(|s| step.inverse_mass(s.body) == 0.0));
            let ledge = walk_plane.is_some_and(floor::WalkPlane::ledge);
            let lift = floor.map_or(0.0, |s| {
                let height = walk_plane.and_then(|plane| plane.support_height(pose.pos)).unwrap_or(s.height);
                height + drive.clearance - support_y
            });
            let lift = r.sampled_lift(incoming, floor, lift);
            let previous_floor = r.floor;
            let gap = floor.map_or(f32::INFINITY, |s| pose.pos.y - s.height);
            let sensed = gap <= drive.material_reach(r.in_range);
            r.in_range = sensed;
            if let Some(s) = floor.filter(|_| sensed) {
                let (linear, angular) = step.velocities(s.body);
                let mobile = step.inverse_mass(s.body) > 0.0;
                let point = if mobile { Vec3::new(pose.pos.x, s.height, pose.pos.z) } else { s.point };
                r.floor_offset = point - step.centre(s.body);
                r.floor_velocity = linear + angular.cross(r.floor_offset);
                // impulse-transfer: 40 free-plate endpoints fit the velocity at
                // the root's vertical projection, held for this frame. Refreshing
                // it every tick missed the rider speed by up to 0.749 stud/s.
                if mobile && (r.material_frame != Some(step.state.sched.frame) || r.floor_part != Some(s.part)) {
                    r.planar_floor_velocity = r.floor_velocity;
                }
            }
            r.relative = v - r.floor_velocity;
            let drive_relative = drive_v - r.floor_velocity;
            // At spawn, the same downward spring as a lowered HipHeight acts on a
            // sensed floor. The R6 corner walk started 0.2 stud high and reached
            // -4.541458 studs/s on its first three-tick sample. An airborne landing
            // still follows gravity until the support height itself is crossed.
            if !r.feedback.sampled && drive.state == RUNNING && sensed && lift < 0.0 {
                r.lowering = floor.map(|s| s.part);
            }
            // Rising from an impulse can release the support row. During a HipHeight rise the
            // suspension can brake the upward speed it applied on its preceding tick.
            let lowering = r.lowering.is_some() && floor.map(|s| s.part) == r.lowering && lift < 0.0 && !r.launch_pending;
            if !lowering { r.lowering = None; }
            // (a server's character stands on a still, level floor as a player's own does, whatever else moves in the world or stands
            // beside it: studio_humanoid_stands_up)
            let still_floor = isolated_floor || !fixed && drive.state == RUNNING && drive.can_support && sensed && !r.launch_pending && !r.saw_air
                && !r.touchdown_brake && floor.is_some_and(|s| s.normal == Vec3::Y && step.inverse_mass(s.body) == 0.0 && step.velocities(s.body) == (Vec3::ZERO, Vec3::ZERO));
            // A supported rider raised above the target can coast or be pulled
            // back on this tick. The direct-write and lowered-floor controls
            // agree. Larger HipHeight changes keep their existing suspension.
            let above_target = (still_floor || ledge) && sensed && lift < 0.0;
            let lowering = if above_target { motion::pulls_down(lift, drive_relative.y, drive.clearance, step.dt) } else { lowering };
            // In walking/other both roots kept ground traction while a side
            // contact gave them small positive vertical speeds. A loaded spring
            // can still push up as it approaches its target. A launch or a large
            // external upward impulse separates the rider from the floor.
            let loaded = motion::spring_acceleration(lift, drive_relative.y) >= -drive.gravity;
            let previous_support = r.support_speed;
            let retained = previous_support.is_some() && floor.is_some_and(|s| Some(s.part) == r.floor_part);
            // After a loose floor sinks under its rider the support still pushes up by one float step, even
            // when the two positions round to exact contact. Keep that history while the rider stays on it.
            if !retained { r.written_speed = None; }
            r.floor_dipped = retained && (r.floor_dipped || floor.is_some_and(|s| {
                r.floor_velocity.y < 0.0 && step.inverse_mass(s.body) > 0.0 && s.height + r.floor_velocity.y * step.dt < s.height
            }));
            // state-transitions/disable-Landed sensed Brick in Freefall and fell
            // below 1.7 studs of clearance. The other two disabled-state controls
            // settled at three studs in Running or Landed on the same catch floor.
            let suspended = if above_target { lowering } else if still_floor && !ledge && lift >= 0.0 { true } else {
                drive.can_support && floor.is_some() && (lift >= -motion::SUPPORT_SLOP || lowering || retained && loaded) && !r.launch_pending && drive.state != JUMPING
                    && (loaded || drive_relative.y <= motion::REST_SPEED || r.support_speed.is_some_and(|last| drive_relative.y <= last + motion::REST_SPEED) || lowering && r.onset)
            };
            // A mover on the rider: the Humanoid works its change out for two ticks from where the first finds it, as if nothing else acted,
            // and gives half of it in each. So 1,000 N drives an 11.9-mass rig sideways at 0.82 studs/s, not the 0.56 of a brake that
            // sees each tick's speed, and a lift of 1.1 to 1.4 weights holds it 0.08 to 0.12 studs up, where the spring's pull on the
            // first tick and none on the second balance it. From 1.7 weights on the pull never starts, as `pulls_down` has it. A BodyForce
            // or BodyThrust it sees as it does gravity, and holds against it: 10 weights lift it 0.19 studs, and sideways it holds with
            // what its feet have, 8,300 N of 20,000 here. With a constraint solved on the rider, even one that turns it at 0, or on a
            // loose platform that is awake, whatever its mass, it does see each tick, and the platform bears the Humanoid's own force
            // alone. Asleep, a loose platform is like an anchored one. Off its feet it sees each tick too, and counts no BodyForce.
            // (Studio 0.751, a play test's client and server: tools/parity/probes/studio_character_movers.luau)
            let held = acted.is_some() && incoming.is_none() && drive.driven() && !r.launch_pending && !matches!(drive.state, JUMPING | CLIMBING) && !r.swims();
            let acted = acted.unwrap_or_default();
            let ground = floor.filter(|_| sensed && drive.can_support);
            let traction = floor.filter(|_| sensed && (drive.state == RUNNING || ground.is_some()));
            let body_force = traction.map_or(Vec3::ZERO, |_| acted.body_force * step.inverse_mass(body));
            // (and a walk that asks for 21 studs/s or more goes tick by tick, as it does alone: 1,000 N hold one of 24 to 23.44, not 23.18)
            // (several Humanoids in one assembly go tick by tick too: loopback/studio_humanoids_in_one_assembly)
            let single = sharing || acted.solved || traction.is_none() || ground.is_some() && lift > motion::PAIRED_SAG
                || drive.walk.velocity(drive.speed).length() >= translation::FINE_SPEED
                || floor.is_some_and(|s| step.awake(s.body) && step.inverse_mass(s.body) != 0.0);
            // (its second half is for the very next tick: asleep, seated or let go in between, the rider starts another)
            let half = r.pushed_pair.take().filter(|half| !single && half.0 == step.fine_tick()).map(|half| half.1);
            // (above its standing height a character in the air falls, on its way up and down alike: the pull was measured on ones that stand)
            let height = ground.map(|_| lift).filter(|&lift| lift >= -motion::SUPPORT_SLOP || drive.state != FREEFALL);
            let pushed_change = held.then(|| half.unwrap_or_else(|| {
                let normal = traction.map_or(Vec3::Y, |s| r.walk_plane.map_or(s.normal, |p| p.normal));
                let flat = motion::walk_velocity(drive.walk, drive.speed, normal, drive.slope_cos).with_y(0.0);
                let acceleration = traction.map_or(motion::AIR_ACCELERATION, |s| motion::traction(s.friction, step.inverse_mass(body).recip()));
                let start = if traction.is_some() { r.relative } else { v };
                let pair = motion::pushed_change(start, flat, acceleration, height, drive.clearance, drive.gravity, body_force, if single { 1 } else { 2 }, step.dt);
                r.pushed_pair = (!single).then_some((step.fine_tick() + 1, pair));
                pair
            }));
            let suspended = pushed_change.map_or(suspended, |pair| pair.supports);
            // (each tick takes off the BodyForces it has itself: one gone or come between the two is not felt before the next pair)
            let pushed_change = pushed_change.map(|pair| pair.change - body_force);
            // In rig-comparison both roles expose the material for the root's
            // starting height on the frame, including on the way up through a jump.
            if r.material_frame != Some(step.state.sched.frame) {
                r.material_frame = Some(step.state.sched.frame);
                let material_floor = observation.floor.filter(|s| pose.pos.y - s.height <= drive.material_reach(previous_floor.is_some()));
                r.sensed_floor = material_floor.map(|s| s.part);
                r.floor = material_floor.filter(|_| drive.state != DEAD).and_then(|s| s.material);
                // A Humanoid sits down on the seat it senses as its floor, as high above it as that is, so before its feet get there
                // (Studio 0.751: tools/parity/probes/loopback/studio_seat_touch_floor.luau, which reads SeatPart). No Touched is
                // fired for it. CanTouch counts as the seat becomes the floor: switched on later, it seats nobody.
                let seat = r.sensed_floor.filter(|&part| [names.seat, names.vehicle_seat].contains(&step.state.dom.at(part).class)
                    && matches!(drive.state, RUNNING | LANDED | FREEFALL));
                if seat != r.seat_below {
                    r.seat_below = seat;
                    let touch = |part| step.state.dom.boolean(part, names.can_touch) != Some(false);
                    landings.extend(seat.filter(|&seat| touch(seat) && touch(drive.root)).map(|seat| (seat, drive.root, true)));
                }
                // In 13 decisive rig-comparison/vertical-reach intervals the
                // stronger speed brake acted on the first full Running sample
                // below the target, after Air. Short rises that kept their floor
                // continued using the ordinary spring.
                r.touchdown_brake = r.saw_air && r.floor.is_some() && gap <= drive.clearance && drive.state == RUNNING;
                if r.floor.is_none() { r.saw_air = true; }
                else if gap <= drive.clearance { r.saw_air = false; }
            }
            r.floor_part = floor.filter(|_| sensed).map(|s| s.part);
            if previous_floor != r.floor && !r.changed { changed.push(r.id); r.changed = true; }
            r.feedback.sampled = true;
            r.feedback.seat = floor.filter(|s| suspended && [names.seat, names.vehicle_seat].contains(&step.state.dom.at(s.part).class)).map(|s| s.part);
            r.feedback.ground = sensed && (suspended || r.relative.y <= motion::REST_SPEED);
            // external-forces/impulse-ledge lost Concrete at PH51 and entered
            // Freefall at PH57. Its spring had already let go at PH49.
            r.feedback.airborne = if sensed || suspended { 0.0 } else { r.feedback.airborne + step.dt };
            r.feedback.speed = v.length();
            r.feedback.spin = spin.length();
            if !drive.driven() {
                r.support_speed = None;
                continue;
            }
            let mass = step.inverse_mass(body).recip();
            if !mass.is_finite() { continue; }
            if r.swims() {
                r.support_speed = None;
                r.root_arm = pose.rot.transpose() * (pose.pos - step.centre(body));
                let tick = step.fine_tick();
                let jumps = step.state.humanoids.jumps(r.id);
                if jumps && r.pushed.is_none() {
                    r.pushed = Some(tick);
                    pushes.push(r.id);
                }
                let jumps = jumps && r.pushed == Some(tick);
                swim::emit(step, rows, r, body, pose, mass, jumps);
                for row in &mut rows[first_row..] { row.mechanism = Some(r.id); }
                continue;
            }
            let contact = step.has_contact_candidate(body);
            let mut walking_off = false;
            if drive.state == CLIMBING && let Some(ladder) = ladder {
                // climbing: 5.6, 11.2 and 16.8 at WalkSpeed 8, 16 and 24. Across four
                // ticks 10.3924026 approached 11.2 to 11.1840296. A three-tick stop
                // left 0.5906249 of the initial 11.2 studs/s.
                let offset = pose.pos - step.centre(ladder.body);
                let (linear, angular) = step.velocities(ladder.body);
                let relative = drive_v - (linear + angular.cross(offset));
                let along = drive.walk.scaled().dot(ladder.toward);
                // In both climbing/away takes the first return to Concrete turned
                // the rig and drove it outward at WalkSpeed while still Climbing.
                // The next sample retained 0.375 of its vertical error per tick.
                walking_off = sensed && along < 0.0;
                let wanted = if walking_off { 0.0 } else { 0.7 * drive.speed * along };
                let speed = relative.y + (wanted - relative.y) * (150.0 * step.dt).min(1.0);
                // In climbing/ladder-2 the head hit an anchored rung. A free
                // tick called for +8.60957 studs/s including gravity support,
                // while the measured non-gravity change was only +2.78218.
                // Leave the contact solver free to oppose the sampled drive.
                let limits = if contact && step.inverse_mass(ladder.body) == 0.0 {
                    let effort = mass * (speed - relative.y + drive.gravity * step.dt);
                    [effort.min(0.0), effort.max(0.0)]
                } else { [f32::NEG_INFINITY, f32::INFINITY] };
                rows.push(Row::point([ladder.body, body], [offset, Vec3::ZERO], Vec3::Y,
                    speed + (v.y - drive_v.y), limits));
                self.supports.push((body, ladder.body));
                if step.inverse_mass(ladder.body) != 0.0 { count_drive(&mut self.uses, self.generation, ladder.body); }
                r.support_speed = None;
                if !walking_off {
                    // Reacquiring the truss in the air braked the inward speed from
                    // -16 to -13.617 and -11.829 over four and three ticks (143/s).
                    let planar = Vec3::new(relative.x, 0.0, relative.z);
                    let acceleration = floor.filter(|_| sensed).map_or(motion::AIR_ACCELERATION, |s| motion::traction(s.friction, mass));
                    let target = motion::drive_speed(planar, Vec3::ZERO, acceleration, step.dt);
                    for axis in [Vec3::X, Vec3::Z] {
                        let effort = (target - planar).dot(axis) * mass;
                        let limits = if fixed { [effort, effort] } else { [effort.min(0.0), effort.max(0.0)] };
                        rows.push(Row::point([ladder.body, body], [offset, Vec3::ZERO], axis, (target + (v - drive_v)).dot(axis), limits));
                    }
                    let tilt = pose.rot.y_axis.cross(Vec3::Y);
                    let restore = motion::upright_speed(tilt, drive_spin, true, step.dt, decay[0]);
                    if contact || fixed {
                        contact_torque(rows, step, body, restore, None, drive_spin * decay[0]);
                    } else {
                        for axis in [Vec3::X, Vec3::Z] { rows.push(single_angular(body, axis, restore.dot(axis))); }
                    }
                    for row in &mut rows[first_row..] { row.mechanism = Some(r.id); }
                    continue;
                }
            }
            let ground = floor.filter(|_| suspended && !walking_off);
            // external-forces: at PH50 both idle and ledge rigs were rising at
            // +10.095 with vx 21.7542. Four ticks later the broad Concrete floor
            // braked to 5.59034, the lost ledge to 19.37087. Both still read Running.
            let traction = ground.or_else(|| floor.filter(|_| (drive.state == RUNNING || walking_off) && sensed));
            let level = ground.is_some_and(|s| s.normal == Vec3::Y && step.velocities(s.body).1 == Vec3::ZERO);
            let isolated = !fixed && step.uncoupled(body) && observation.clear && level && ground.is_some_and(|s| step.inverse_mass(s.body) == 0.0);
            let mobile_floor = traction.filter(|s| step.inverse_mass(s.body) != 0.0);
            if let Some(s) = mobile_floor { count_drive(&mut self.uses, self.generation, s.body); }
            if let Some(s) = ground {
                let next_speed = |v: f32| if lowering {
                    motion::lowering_speed(lift, v, drive.clearance, drive.gravity, step.dt)
                } else if r.touchdown_brake && lift >= 0.0 {
                    motion::touchdown_speed(lift, v, step.dt)
                } else {
                    // yaw-height-cadence: with 0.20 more HipHeight at g=24 the character
                    // coasts from 0.13 studs below its new height on, 0.4 lost per four ticks.
                    if still_floor && !ledge && lift >= 0.0 { motion::rising_speed(lift, lift + support_y - pose.pos.y, v, drive.clearance, drive.gravity, step.dt) }
                    else { motion::support_speed(lift, v, step.dt) }
                };
                let target = if let Some(change) = pushed_change {
                    drive_relative.y + change.y
                } else if r.onset && !isolated_floor {
                    // standing-onset: hold position for two velocity ticks and integrate
                    // their final speed over both intervals, on the first moving frame only.
                    r.pair_speed.take().unwrap_or_else(|| {
                        let first = next_speed(drive_relative.y);
                        let second = next_speed(first);
                        r.pair_speed = Some(second);
                        second
                    })
                } else { next_speed(drive_relative.y) };
                r.support_speed = Some(target);
                let mut limits = [f32::NEG_INFINITY, f32::INFINITY];
                let mut pulls = false;
                let target = if fixed {
                    // In both external-forces takes, a grounded +15 Y impulse
                    // retained its speed for two ticks. The sampled support
                    // still balanced gravity during that first physical group.
                    let change = target - drive_relative.y;
                    if step.inverse_mass(s.body) == 0.0 || pushed_change.is_some() {
                        let effort = mass * (change + drive.gravity * step.dt);
                        limits = [effort, effort];
                        pulls = effort < 0.0 && step.inverse_mass(s.body) != 0.0;
                    }
                    r.relative.y + change
                } else { target };
                // (the pull on a rider a mover lifts doesn't lift a loose platform: one of twice its mass stayed down to 0.01 studs)
                rows.push(if pulls { single_linear(body, Vec3::Y, target, limits) } else { floor_row(step, body, s, Vec3::Y, target, limits) });
                self.supports.push((body, s.body));
            } else { r.support_speed = None; }
            if r.launch_pending {
                if r.jumped_from_climb {
                    // truss-release: 84 launches on two faces preserved the tangent
                    // velocity. The impulse points halfway up and back from the root,
                    // including when the root is yawed away from the truss normal.
                    let back = pose.rot.z_axis;
                    let horizontal = Vec3::new(back.x, 0.0, back.z).normalize_or_zero();
                    let axis = (Vec3::Y + horizontal).normalize();
                    let target = drive.launch + drive.gravity * step.dt;
                    let impulse = (target - drive_v.dot(axis)) * mass;
                    rows.push(single_linear(body, axis, target, [impulse, impulse]));
                    r.launch_pending = false;
                } else {
                    // When a jump falls short of its speed the motor repeats it on the next tick.
                    // A settled platform adds no speed even if it is awake and still has a velocity
                    // too small to change its height (Studio 0.751, api_jump_floor_writes).
                    let free = retained && incoming.is_none() && !acted.pushed;
                    let y = pose.pos.y;
                    let resting = previous_support.is_some_and(|speed| {
                        y + speed * step.dt == y && (r.floor_dipped || lift > 0.0 && speed > 0.0)
                    });
                    // A fixed conveyor's velocity is authored, even if it would not move the
                    // surface one float step. Only a loose floor can have residual drift.
                    let settled = r.floor_velocity.y == 0.0 || floor.is_some_and(|s| {
                        step.inverse_mass(s.body) > 0.0 && s.height + r.floor_velocity.y * step.dt == s.height
                    });
                    let launch_mass = step.mass(body);
                    let mut target = drive.launch + r.floor_velocity.y + (v.y - drive_v.y);
                    let mut before = v.y;
                    if free && resting && settled && y + v.y * step.dt == y {
                        let written = r.written_speed.take();
                        let residual = written.and_then(|(tick, speed)| {
                            let elapsed = step.fine_tick().saturating_sub(tick);
                            motion::in_motion::rise_after_write(y, speed, elapsed, launch_mass, drive.gravity, step.dt)
                        });
                        // Discard a write that moved the body out of this range. Use the steady
                        // rise again once both published velocities have gone to zero.
                        let stopped = v.y == 0.0 && r.floor_velocity.y == 0.0;
                        if written.is_none() || residual.is_some() || stopped {
                            target = drive.launch;
                            before = residual.unwrap_or_else(|| motion::in_motion::settled_rise(y));
                        }
                    }
                    rows.push(single_linear(body, Vec3::Y, target, [0.0, f32::INFINITY]));
                    r.launch_pending = false;
                    let short = free && motion::launch_falls_short(target, before, launch_mass, drive.gravity, step.dt);
                    r.weightless = short.then(|| step.fine_tick() + 1);
                }
            } else if r.weightless.take() == Some(step.fine_tick()) {
                let weight = mass * drive.gravity * step.dt;
                rows.push(single_linear(body, Vec3::Y, v.y, [weight, weight]));
            }
            let walk_normal = traction.map_or(Vec3::Y, |s| r.walk_plane.map_or(s.normal, |p| p.normal));
            let desired = motion::walk_velocity(drive.walk, drive.speed, walk_normal, drive.slope_cos);
            let relative = if mobile_floor.is_some() { drive_v - r.planar_floor_velocity }
                else if traction.is_some() { drive_relative } else { drive_v };
            let relative = if sharing && let Some(root) = step.part_pose(joints::step_root(step.state, &self.reflection, step.root(body))) { relative + drive_spin.cross(root.pos - step.centre(body)) } else { relative };
            let current = Vec3::new(relative.x, 0.0, relative.z);
            let flat = Vec3::new(desired.x, 0.0, desired.z);
            // traction-inertia: horizontal acceleration scales with assembly mass and
            // mixed friction, with the same coefficient at all three Workspace gravities.
            let acceleration = traction.map_or(motion::AIR_ACCELERATION, |s| motion::traction(s.friction, mass));
            let target = pushed_change.map_or_else(|| motion::drive_speed(current, flat, acceleration, step.dt), |change| current + change.with_y(0.0));
            let cap = mass * acceleration * step.dt;
            let planar_axes: &[Vec3] = if r.jumped_from_climb { &[] } else { &[Vec3::X, Vec3::Z] };
            if sharing && !planar_axes.is_empty() { self.walks.push(Walk { body, part: drive.root, turn: (0, step.state.dom.sibling_place(r.id)), row: rows.len(), error: flat - current, body_force: body_force.with_y(0.0), acceleration }); }
            for &axis in planar_axes {
                let speed = target.dot(axis);
                if isolated && speed == current.dot(axis) { self.redundant.push((rows.len(), body)); }
                // wall-oblique: on the smooth wall the sustained tangential loss
                // was 0.04250–0.04251 studs/s, the mixed wall friction times the
                // requested normal speed. Bound each component by the walking
                // impulse computed before contacts, including at a zero speed error.
                let effort = (speed - current.dot(axis)) * mass;
                let limits = if fixed || mobile_floor.is_some() {
                    // A running +16 X rig received +32 Z and ended the frame at
                    // +16 X / +23.9181 Z. Only the last two ticks braked the push.
                    [effort, effort]
                } else if contact {
                    [effort.min(0.0), effort.max(0.0)]
                } else { [-cap, cap] };
                rows.push(match traction {
                    Some(s) => {
                        let mut row = floor_row(step, body, s, axis, speed, limits);
                        // impulse-transfer: across 40 free-plate samples with
                        // either mass, the plate took 10% of the opposing planar
                        // impulse. A vertical kick left it at rest.
                        if mobile_floor.is_some() {
                            row.jacobian[0].linear *= 0.1;
                            row.jacobian[0].angular = r.floor_offset.cross(row.jacobian[0].linear);
                        }
                        row
                    }
                    None => single_linear(body, axis, speed, limits),
                });
            }
            let tilt = pose.rot.y_axis.cross(Vec3::Y);
            let supported = ground.is_some() || drive.state == CLIMBING;
            let restore = motion::upright_speed(tilt, drive_spin, supported, step.dt, decay[0]);
            let upright = isolated && tilt == Vec3::ZERO && spin.x == 0.0 && spin.z == 0.0 && step.upright_principal_axis(body);
            let heading = flat.normalize_or_zero();
            let (yaw, yaw_rest) = if drive.state == JUMPING {
                // In both matched-rig jumps the launch frame retained its prior spin,
                // subject only to CORE's free angular decay. The air motor resumed one frame later.
                (None, false)
            } else if let Some(turn) = drive.walk.face.filter(|_| drive.rotates) {
                let angle = motion::camera_turn(turn, supported);
                let target = r.turning.speed(step.state.sched.frame, angle, drive_spin.y, step.dt, false, decay);
                (Some(target), angle == 0.0 && r.turning.can_skip_straight())
            } else if drive.rotates && (heading != Vec3::ZERO || walk_pairs.is_some() && r.turning.has_heading() && drive_spin.y != 0.0) {
                let forward = -pose.rot.z_axis;
                // speed-change-and-height-return: with no further heading request,
                // yaw decayed from -2.566746 to -0.296766 over four fine ticks.
                let angle = if heading == Vec3::ZERO { 0.0 } else { forward.cross(heading).y.atan2(forward.dot(heading)) };
                let paired = !sharing && walk_pairs.unwrap_or(drive.state == RUNNING && level && r.relative.y.abs() <= motion::REST_SPEED && !r.onset);
                let target = r.turning.speed(step.state.sched.frame, angle, drive_spin.y, step.dt, paired, decay);
                (Some(target), angle == 0.0 && r.turning.can_skip_straight())
            } else {
                // One that faces nowhere brakes its spin by 100 of it a second, on the ground and in the air: each tick leaves 0.583 of it
                // (Studio 0.751, loopback/studio_humanoid_spin.luau). A rider brakes a mover's turn so too: 10,000 of torque turns this one
                // at 9.63 rad/s, and an AngularVelocity of 7 rad/s with as much reaches it (the same probe as above).
                r.turning.reset();
                r.braked = Some(step.state.sched.frame);
                let left = motion::braked_spin(drive_spin.y, step.dt, decay[0]);
                // (one of several in an assembly never ends it whole: each would take all of it away, one after the other)
                if held || sharing { (Some(left), false) }
                else { ((drive_spin.y != 0.0).then_some(if drive_spin.y.abs() < motion::LEAST_SPIN { 0.0 } else { left }), drive_spin.y == 0.0) }
            };
            // (of several in one assembly each turns it as it would alone, one that faces nowhere against its spin: studio_humanoids_in_one_assembly)
            if contact || fixed || sharing {
                contact_torque(rows, step, body, restore, yaw, drive_spin * decay[0]);
            } else {
                for axis in [Vec3::X, Vec3::Z] {
                    if upright { self.redundant.push((rows.len(), body)); }
                    rows.push(single_angular(body, axis, restore.dot(axis)));
                }
                if let Some(target) = yaw { rows.push(single_angular(body, Vec3::Y, target)); }
            }
            if first && !trial && r.input_frame != step.state.sched.frame && drive.state == RUNNING
                && upright && yaw_rest && spin == Vec3::ZERO && pose.rot.y_axis == Vec3::Y
                && current == flat && r.relative.y.abs() <= motion::REST_SPEED && r.floor_velocity == Vec3::ZERO
                && r.support_speed.is_some() && r.lowering.is_none() && !r.onset && r.pair_speed.is_none()
                && r.feedback.seat.is_none() && ladder.is_none() && drive.walk.face.is_none()
                && let Some(s) = ground {
                steady.riders.push(steady::Rider { body, root: drive.root, floor: s.part, size: drive.size, reach,
                    turning: (drive.rotates && heading != Vec3::ZERO).then_some(slots[id.index as usize]) });
            }
            if walkers.check && let Some(floor) = walkers.mixed.floor(body).or_else(|| walkers.slices.floor(index)) {
                assert_eq!(self.uses[body], (self.generation, 1));
                assert_eq!(self.supports.last(), Some(&(body, floor)));
            }
            for row in &mut rows[first_row..] { row.mechanism = Some(r.id); }
        }
        if !self.walks.is_empty() { share_walk(&mut self.walks, step, &self.reflection, rows); }
        // A second humanoid can stand on this rig across a gap, or share its
        // assembly. Retain the complete motor for either form of coupling.
        if first { steady.riders.retain(|r| self.uses[r.body].1 == 1); }
        let can_wake_support = self.supports.iter().any(|&(_, floor)| step.inverse_mass(floor) > 0.0 && !step.awake(floor));
        if !self.redundant.is_empty() && !steady.ordinary_rows() && !can_wake_support {
            let mut candidates = self.redundant.iter().copied().peekable();
            let mut write = start;
            for read in start..rows.len() {
                if let Some((_, body)) = candidates.next_if(|(index, _)| *index == read)
                    && self.uses[body].1 == 1 { continue; }
                if read != write { rows[write] = rows[read]; }
                write += 1;
            }
            rows.truncate(write);
        }
    }

    fn supports(&self) -> &[(BodyId, BodyId)] { &self.supports }

}

/// Humanoids in one assembly all steer the velocity of its AssemblyRootPart, in each tick one after the other ([`take_turns`]). Each
/// counts what those before it gave as it does a BodyForce, with no more than its own feet can hold. So one that walks beside one
/// that stands gets 16 studs/s, 9.9, 6.1 or none, by which of them is the assembly's root, whether they turn and how fast they went before
/// (Studio 0.751, a play test's server: tools/parity/probes/loopback/studio_humanoids_in_one_assembly.luau).
fn share_walk(walks: &mut [Walk], step: &Step<'_>, reflection: &Reflection, rows: &mut [Row]) {
    walks.sort_unstable_by_key(|w| (w.body, w.row));
    for walks in walks.chunk_by_mut(|a, b| a.body == b.body) {
        take_turns(walks, step, reflection);
        let mut given = Vec3::ZERO;
        for w in walks {
            let change = motion::drive_change(w.error, given + w.body_force, w.acceleration, step.dt);
            given += change;
            for (row, effort) in rows[w.row..].iter_mut().zip([change.x, change.z]) {
                (row.min_impulse, row.max_impulse) = (effort * step.mass(w.body), effort * step.mass(w.body));
            }
        }
    }
}

/// Puts the walks of one assembly in the order they take turns in: that of their root parts in the list GetConnectedParts(true) gives
/// from its AssemblyRootPart, and Humanoids that share one as their Model lists them (the same probe, and studio_humanoid_turns.luau).
/// A constraint to another assembly can make another part that root, and with it the order and the steered velocity others, though it
/// holds nothing: with a slack rope one that walked at 9.89 studs/s from rest stands (studio_humanoid_roots.luau)
fn take_turns(walks: &mut [Walk], step: &Step<'_>, reflection: &Reflection) {
    if walks.iter().any(|w| w.part != walks[0].part) {
        let places = parts::walk_places(step.state, reflection, joints::step_root(step.state, reflection, step.root(walks[0].body)));
        for w in walks.iter_mut() { w.turn.0 = places.get(&w.part).copied().unwrap_or(u32::MAX); }
    }
    walks.sort_unstable_by_key(|w| (w.turn, w.row));
}

fn floor_row(step: &Step<'_>, body: BodyId, floor: Surface, axis: Vec3, target: f32, limits: [f32; 2]) -> Row {
    Row::point([floor.body, body], [floor.point - step.centre(floor.body), Vec3::ZERO], axis, target, limits)
}

fn single_linear(body: BodyId, axis: Vec3, target: f32, limits: [f32; 2]) -> Row {
    Row::single(body, Jacobian { linear: axis, angular: Vec3::ZERO }, target, limits)
}

#[doc(hidden)]
pub fn single_angular(body: BodyId, axis: Vec3, target: f32) -> Row {
    Row::single(body, Jacobian { linear: Vec3::ZERO, angular: axis }, target, [f32::NEG_INFINITY, f32::INFINITY])
}

// In wall-oblique both rotating rigs turned from their input heading of −63.42°
// to about −90° against either wall. Apply the torque that produces the free
// servo response. A contact can add its own angular impulse in the same solve.
fn contact_torque(rows: &mut Vec<Row>, step: &Step<'_>, body: BodyId, upright: Vec3, yaw: Option<f32>, free_spin: Vec3) {
    let target = Vec3::new(upright.x, yaw.unwrap_or(free_spin.y), upright.z);
    torque(rows, step, body, target - free_spin);
}

/// The impulse that turns the body's spin by `change`, whatever else acts on it.
fn torque(rows: &mut Vec<Row>, step: &Step<'_>, body: BodyId, change: Vec3) {
    let impulse = step.angular_impulse(body, change);
    let magnitude = impulse.length();
    if magnitude > 0.0 && magnitude.is_finite() {
        let axis = Jacobian { linear: Vec3::ZERO, angular: impulse / magnitude };
        rows.push(Row::single(body, axis, 0.0, [magnitude, magnitude]));
    }
}

// A write to any part sets the assembly's speed for the next tick. Even writing zero to a sleeping
// character overrides its small rise on that tick. A spin write keeps the center's speed.
fn speed_written(state: &mut State, reflection: &Reflection, part: InstanceId, assembly_velocity: NameId) {
    let Some(tick) = state.physics.as_deref().map(|scene| scene.clock.next) else { return };
    let Some(control) = state.humanoids.control.clone() else { return };
    if control.borrow().rigs.is_empty() { return; }
    // Gravity has republished the motion. Legacy Velocity includes this part's rotation
    // around the center, not just the rise that sets up the jump (api_jump_floor_limb).
    let Some(speed) = state.dom.raw_get(part, assembly_velocity).and_then(frame::vector_of) else { return };
    // A weld can join or leave between physics steps. Use the same current assembly as
    // gravity::assign, including massless accessories (Studio 0.751, api_jump_floor_weld).
    let parts = joints::assembly_parts(state, reflection, part);
    let Controllers { activity, slots, rigs, .. } = &mut *control.borrow_mut();
    for &root in parts.iter() {
        let Some(riders) = activity.by_root.get(root.index as usize) else { continue };
        for id in riders {
            let rig = &mut rigs[slots[id.index as usize]];
            if rig.drive.root == root { rig.written_speed = Some((tick, speed.y)); }
        }
    }
}

pub(in crate::world) fn install(engine: &Rc<Engine>) -> Option<Handle> {
    seat::install(engine);
    let controls = Rc::new(RefCell::new(Controllers { names: Names::new(&engine.reflection)?, rigs: Vec::new(), slots: Vec::new(),
        holders: Vec::new(), activity: activity::Activity::default(), changed: Vec::new(), pushes: Vec::new(), landings: Vec::new(),
        walkers: walk::Batch::new(),
        steady: steady::Steady::default(), translation: translation::Groups::new(engine),
    }));
    let humanoid = engine.reflection.class_id("Humanoid")?;
    for (name, relative) in [("GetMoveVelocity", false), ("GetRelativeVelocityAtFloor", true)] {
        let method_name = engine.reflection.name_id(name)?;
        let drivers = controls.clone();
        engine.behaviors.borrow_mut().add_method(humanoid, method_name, crate::services::method(move |lua, engine, id, _| {
            let state = engine.state.borrow();
            let drivers = drivers.borrow();
            // Creator Hub Humanoid: retain the last floor's point velocity in flight.
            let v = drivers.index(id).map_or(Vec3::ZERO, |i| {
                let rig = &drivers.rigs[i];
                if relative {
                    if state.dom.get(rig.drive.root).is_none() { return Vec3::ZERO; }
                    let v = state.dom.raw_get(rig.drive.root, drivers.names.velocity).and_then(frame::vector_of).unwrap_or_default();
                    rig.relative_velocity(&state, &drivers.names, v)
                } else { rig.drive.walk.velocity(rig.drive.speed) }
            });
            Ok(crate::lua::values([crate::lua::convert::to_lua(lua, engine, &frame::vector_value(v))?]))
        }));
    }
    rows::register(engine, Motors { controls: controls.clone(), supports: Vec::new(), redundant: Vec::new(), uses: Vec::new(), acted: Vec::new(), walks: Vec::new(), reflection: engine.reflection.clone(), generation: 0 });
    let properties: Vec<_> = ["RigType", "HipHeight", "WalkSpeed", "AutoRotate", "MaxSlopeAngle",
        "UseJumpPower", "JumpPower", "JumpHeight", "Gravity"].iter().filter_map(|s| engine.reflection.name_id(s)).collect();
    let assembly_velocity = controls.borrow().names.velocity;
    let linear = [assembly_velocity, engine.reflection.name_id("Velocity")?];
    let velocity_reflection = engine.reflection.clone();
    let part = velocity_reflection.class_id("BasePart")?;
    let observe = move |state: &mut State, id: InstanceId, _: NameId| {
        if !state.quiet_write && !state.gravity.stepping
            && let Some(obj) = state.dom.get(id) && velocity_reflection.class(obj.class).is_a(part) {
            speed_written(state, &velocity_reflection, id, assembly_velocity);
        }
    };
    engine.hooks.borrow_mut().add_non_motion_hook(&linear, Box::new(observe.clone()));
    engine.hooks.borrow_mut().property_unchanged.push(Box::new(move |state, id, name| {
        if linear.contains(&name) { observe(state, id, name); }
    }));
    let gravity = controls.borrow().names.gravity;
    let cache = controls.clone();
    // Both rig observers reject quiet writes.
    engine.hooks.borrow_mut().add_non_motion_hook(&properties, Box::new(move |state, id, name| {
        if state.quiet_write { return; }
        let mut drivers = cache.borrow_mut();
        if name == gravity {
            for rig in &mut drivers.rigs { rig.settings_dirty = true; }
        } else if let Some(i) = drivers.index(id) {
            drivers.rigs[i].settings_dirty = true;
        }
    }));
    let reflection = engine.reflection.clone();
    let cache = controls.clone();
    let watched: Vec<_> = ["Name", "Size", "CollisionGroup", "CollisionGroupId"]
        .iter().filter_map(|s| reflection.name_id(s)).collect();
    // A quiet write never invalidates the rig holder.
    engine.hooks.borrow_mut().add_non_motion_hook(&watched, Box::new(move |state, id, name| {
        if !state.quiet_write
            && let Some(obj) = state.dom.get(id) && reflection.class(obj.class).is_a(part) {
            cache.borrow_mut().invalidate_holder(state, obj.parent);
            if name == crate::K::Name as NameId {
                crate::world::humanoid::limb_renamed(state, id);
            }
        }
    }));
    let reflection = engine.reflection.clone();
    let owner = Rc::downgrade(engine);
    let cache = controls.clone();
    engine.hooks.borrow_mut().hierarchy_changed.push(Box::new(move |state, id, old, new| {
        let Some(obj) = state.dom.get(id) else { return };
        if obj.class == humanoid && old.is_some() && old != new {
            cache.borrow_mut().release(state, id);
            for holder in [old, new].into_iter().flatten() {
                crate::world::humanoid::limbs_reset(state, holder);
            }
        } else if reflection.class(obj.class).is_a(part) {
            let mut drivers = cache.borrow_mut();
            drivers.invalidate_holder(state, old);
            drivers.invalidate_holder(state, new);
            drop(drivers);
            if let Some(engine) = owner.upgrade() {
                crate::world::humanoid::limb_moved(&engine, state, id, old, new);
            }
        }
        if let Some(engine) = owner.upgrade() {
            crate::world::humanoid::take_limbs(&engine, state);
        }
    }));
    Some(controls)
}

pub(in crate::world) enum SpeedReport { Change, EnterDrive, State(u8) }

/// speed-events measured these signals after Heartbeat and before Stepped. Reads
/// inside the callback saw the current root and support velocities, including a
/// conveyor's newly assigned velocity while the rider was still stationary.
pub(in crate::world) fn speed_event(state: &mut State, id: InstanceId, report: SpeedReport) -> bool {
    let Some(handle) = &state.humanoids.control else { return false };
    let reading = {
        let mut controls = handle.borrow_mut();
        let Some(i) = controls.index(id) else { return false };
        let Controllers { names, rigs, .. } = &mut *controls;
        let r = &mut rigs[i];
        let kind = match report { SpeedReport::Change => r.drive.state, SpeedReport::EnterDrive => RUNNING, SpeedReport::State(s) => s };
        if !matches!(kind, RUNNING | CLIMBING | SWIMMING) || state.dom.get(r.drive.root).is_none() { return false; }
        let v = state.dom.raw_get(r.drive.root, names.velocity).and_then(frame::vector_of).unwrap_or_default();
        let (event, speed) = if kind == CLIMBING {
            (names.climbing, v.y)
        } else if kind == SWIMMING {
            // (the root's own speed, which a turning body's centre doesn't have: 10.99 a frame after a Move the centre was at 7.22)
            let read = |name| state.dom.raw_get(r.drive.root, name).and_then(frame::vector_of).unwrap_or_default();
            let turn = frame::affine_of(state.dom.raw_get(r.drive.root, names.cframe)).matrix3;
            (names.swimming, (v + read(names.angular_velocity).cross((turn * glam::Vec3A::from(r.root_arm)).into())).length())
        } else {
            let relative = r.relative_velocity(state, names, v);
            (names.running, relative.x.hypot(relative.z))
        };
        let filtered = if speed.abs() < 0.5 { 0.0 } else { speed };
        let previous = if matches!(report, SpeedReport::EnterDrive) { 0.0 } else { r.reported_speed };
        let forced = matches!(report, SpeedReport::State(_));
        if !forced && (filtered - previous).abs() <= 0.05 * previous.abs() { return true; }
        r.reported_speed = filtered;
        (event, if forced { speed } else { filtered })
    };
    if instance::has_event_handlers(state, id, reading.0) {
        instance::fire_event(state, id, reading.0, vec![Value::Number(reading.1 as f64)]);
    }
    true
}

/// Each rig's root, how far its floor sensor reaches down from there and to any side (a ladder's and a step's reach with it), and the
/// velocity it is told to walk at.
pub(super) fn sensors(state: &State, mut visit: impl FnMut(InstanceId, f32, f32, Vec3)) {
    let Some(control) = &state.humanoids.control else { return };
    for Rig { drive, .. } in &control.borrow().rigs {
        visit(drive.root, drive.material_reach(true).max(drive.clearance), Footprint::radius(drive.size * 0.5) + climb::reach(drive.is_r15, true), drive.walk.velocity(drive.speed));
    }
}

/// FloorMaterial is sensed in each world.
pub(in crate::world) fn observe_replica(engine: &Engine, state: &mut State, id: InstanceId, root: InstanceId,
    is_r15: bool, legs: [Option<InstanceId>; 2]) {
    let Some(control) = state.humanoids.control.clone() else { return };
    let control = control.borrow();
    let names = &control.names;
    let Some(pose_name) = state.physics.as_deref().map(|scene| scene.names.shape.cframe) else { return };
    let pose = frame::affine_of(state.dom.raw_get(root, pose_name));
    let pose = Pose { pos: pose.translation.into(), rot: pose.matrix3.into() };
    let size = |part| state.dom.raw_get(part, names.size).and_then(frame::vector_of).unwrap_or(Vec3::ZERO);
    let root_size = size(root);
    let clearance = motion::clearance(root_size.y, state.dom.number(id, names.hip).unwrap_or(0.0) as f32, legs.map(|p| p.map_or(0.0, |p| size(p).y)));
    let tracking = state.dom.raw_get(id, names.floor).and_then(Value::as_enum).is_some_and(|m| m != names.air);
    let reach = material_reach(is_r15, tracking, clearance, root_size.y);
    let State { physics, terrain, .. } = &mut *state;
    if let Some(scene) = physics { scene.terrain.ask(terrain, root, pose.pos, reach, Footprint::radius(root_size * 0.5)); }
    let Some(scene) = state.physics.as_deref() else { return };
    let schedule = rows::Schedule { first: scene.clock.next, count: 0, slice: 0, frame_dt: 0.0 };
    let step = Step::new(state, &scene.bodies, &scene.broad, &scene.sources.world_clock, &scene.sources.invalid_rotations, schedule);
    let Some(body) = step.body(root) else { return };
    let sensor = Sensor { pair_margin: false, group: super::group_index(state, root, names.group).map_or(0, |g| 1 << g),
        material_name: names.material, truss: names.truss };
    let footprint = Footprint::from_pose(pose, root_size, reach, 0.0);
    let floor = footprint.sense(&step, body, sensor, Vec3::ZERO, false, false, false).floor;
    let machine = state_machine::state_now(state, &engine.reflection, id);
    let material = floor.filter(|_| machine != Some(DEAD)).and_then(|s| s.material).unwrap_or(names.air);
    set_floor_material(state, &engine.reflection, id, names.floor, material);
}

fn set_floor_material(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId, material: EnumItemId) {
    if state.dom.get(id).is_some() && state.dom.raw_get(id, name).and_then(Value::as_enum) != Some(material) {
        state.dom.exchange(id, name, Value::EnumItem(material));
        instance::fire_computed_changed(state, reflection, id, name);
    }
}

pub(in crate::world) fn death_floor(state: &mut State, reflection: &Reflection, id: InstanceId, entering: bool) {
    let Some(handle) = state.humanoids.control.as_ref() else { return };
    let (name, value) = {
        let mut controls = handle.borrow_mut();
        let Some(i) = controls.index(id) else { return };
        let Controllers { names, rigs, .. } = &mut *controls;
        let r = &mut rigs[i];
        // dead-speed-reentry: the zero-health rig's three StateChanged callbacks
        // already read Air, Concrete, Air. The public state changes ahead of the
        // next physics interval; the underlying floor was sampled on the previous one.
        r.floor = if entering { None } else {
            r.sensed_floor.filter(|&p| state.dom.get(p).is_some())
                .and_then(|p| state.dom.raw_get(p, names.material).and_then(Value::as_enum))
        };
        (names.floor, r.floor.unwrap_or(names.air))
    };
    set_floor_material(state, reflection, id, name, value);
}

pub(super) fn publish(engine: &Engine) {
    let mut state = engine.state.borrow_mut();
    let Some(handle) = state.humanoids.control.clone() else { return };
    let mut controls = handle.borrow_mut();
    if let Some(scene) = &mut state.physics {
        controls.publish_resting(scene, engine.world().workspace);
        scene.events.boarded.append(&mut controls.landings);
    }
    let (floor_name, air) = (controls.names.floor, controls.names.air);
    while let Some(id) = controls.changed.pop() {
        let Some(i) = controls.index(id) else { continue };
        let rig = &mut controls.rigs[i];
        rig.changed = false;
        let material = rig.floor.unwrap_or(air);
        set_floor_material(&mut state, &engine.reflection, id, floor_name, material);
    }
}
