//! What the crate `engine` has of `world::physics::humanoid`, which itself is in `motion`

use super::*;
use glam::Vec3;
use std::cell::RefCell;
use std::rc::Rc;

#[doc(hidden)]
pub type Handle = Rc<RefCell<Controllers>>;

#[doc(hidden)]
pub struct Rig {
    #[doc(hidden)]
    pub id: InstanceId,
    #[doc(hidden)]
    pub holder: InstanceId,
    #[doc(hidden)]
    pub drive: Drive,
    #[doc(hidden)]
    pub sensor: Sensor,
    #[doc(hidden)]
    pub feedback: Feedback,
    #[doc(hidden)]
    pub launch_pending: bool,
    #[doc(hidden)]
    pub jumped_from_climb: bool,
    #[doc(hidden)]
    pub floor: Option<EnumItemId>,
    #[doc(hidden)]
    pub material_frame: Option<u64>,
    #[doc(hidden)]
    pub walk_plane: Option<floor::WalkPlane>,
    #[doc(hidden)]
    pub saw_air: bool,
    #[doc(hidden)]
    pub touchdown_brake: bool,
    #[doc(hidden)]
    pub in_range: bool,
    #[doc(hidden)]
    pub floor_part: Option<InstanceId>,
    #[doc(hidden)]
    pub sensed_floor: Option<InstanceId>,
    /// The seat it senses as the floor it stands on or is about to land on
    #[doc(hidden)]
    pub seat_below: Option<InstanceId>,
    #[doc(hidden)]
    pub floor_offset: Vec3,
    #[doc(hidden)]
    pub floor_velocity: Vec3,
    #[doc(hidden)]
    pub planar_floor_velocity: Vec3,
    #[doc(hidden)]
    pub relative: Vec3,
    #[doc(hidden)]
    pub support_speed: Option<f32>,
    #[doc(hidden)]
    pub floor_dipped: bool,
    /// The first fine tick affected by the last scripted linear velocity write, and its vertical speed.
    #[doc(hidden)]
    pub written_speed: Option<(usize, f32)>,
    #[doc(hidden)]
    pub impulse_lift: Option<(usize, Option<InstanceId>, f32)>,
    #[doc(hidden)]
    pub lowering: Option<InstanceId>,
    #[doc(hidden)]
    pub onset: bool,
    #[doc(hidden)]
    pub pair_speed: Option<f32>,
    // The second half of a pushed rider's pair (motion's `pushed_change`), and the 240 Hz tick it is for
    #[doc(hidden)]
    pub pushed_pair: Option<(usize, motion::Pushed)>,
    /// The 240 Hz tick after a launch in which gravity doesn't act on the rider
    #[doc(hidden)]
    pub weightless: Option<usize>,
    #[doc(hidden)]
    pub turning: motion::Turning,
    /// The frame it last faced nowhere in, so that it brakes any spin it has ([`motion::braked_spin`])
    #[doc(hidden)]
    pub braked: Option<u64>,
    #[doc(hidden)]
    pub settings_dirty: bool,
    #[doc(hidden)]
    pub input_frame: u64,
    #[doc(hidden)]
    pub changed: bool,
    #[doc(hidden)]
    pub reported_speed: f32,
    /// The step of this frame a swimmer's Jump pushed it in ([`Controllers::pushed`]).
    #[doc(hidden)]
    pub pushed: Option<usize>,
    /// Where a swimmer's root is from its body's centre of mass, along the root's axes.
    #[doc(hidden)]
    pub root_arm: Vec3,
    #[doc(hidden)]
    pub binding: activity::Binding,
    #[doc(hidden)]
    pub first_observation: Option<(floor::Observation, Option<climb::Ladder>)>,
    /// The frame the rider's body was last read in.
    #[doc(hidden)]
    pub parts_frame: Option<u64>,
}

impl Rig {
    #[doc(hidden)]
    pub fn change_state(&mut self, next: u8) {
        self.feedback.age = 0.0;
        self.launch_pending = next == JUMPING;
        self.jumped_from_climb = self.drive.state == CLIMBING && next == JUMPING;
        self.turning.reset();
        // (entering the water fires Swimming with 0 and says the speed from there: world/humanoid.rs state_events)
        if next == SWIMMING { self.reported_speed = 0.0; }
    }

    #[doc(hidden)]
    pub fn sampled_lift(&mut self, incoming: Option<rows::IncomingImpulse>, floor: Option<Surface>, lift: f32) -> f32 {
        let Some(sample) = incoming else { self.impulse_lift = None; return lift };
        let part = floor.map(|s| s.part);
        if let Some((tick, support, height)) = self.impulse_lift
            && tick == sample.start_tick && support == part { return height; }
        self.impulse_lift = Some((sample.start_tick, part, lift));
        lift
    }

    #[doc(hidden)]
    pub fn relative_velocity(&self, state: &State, names: &Names, v: Vec3) -> Vec3 {
        let floor = self.floor_part.filter(|&p| state.dom.get(p).is_some()).and_then(|part| {
            let linear = state.dom.raw_get(part, names.velocity).and_then(frame::vector_of)?;
            let spin = state.dom.raw_get(part, names.angular_velocity).and_then(frame::vector_of).unwrap_or_default();
            Some(linear + spin.cross(self.floor_offset))
        }).unwrap_or(self.floor_velocity);
        v - floor
    }
}

#[doc(hidden)]
pub struct Controllers {
    #[doc(hidden)]
    pub names: Names,
    #[doc(hidden)]
    pub rigs: Vec<Rig>,
    #[doc(hidden)]
    pub slots: Vec<usize>,
    #[doc(hidden)]
    pub holders: Vec<usize>,
    #[doc(hidden)]
    pub activity: activity::Activity,
    #[doc(hidden)]
    pub steady: steady::Steady,
    #[doc(hidden)]
    pub walkers: walk::Batch,
    #[doc(hidden)]
    pub translation: translation::Groups,
    #[doc(hidden)]
    pub changed: Vec<InstanceId>,
    /// The swimmers a Jump pushed in this frame.
    #[doc(hidden)]
    pub pushes: Vec<InstanceId>,
    /// The seats that became a Humanoid's floor in this step, each with its root, as [`super::events::Events::boarded`] has them
    #[doc(hidden)]
    pub landings: Vec<(InstanceId, InstanceId, bool)>,
}

impl Controllers {
    #[doc(hidden)]
    pub fn index(&self, id: InstanceId) -> Option<usize> {
        let i = *self.slots.get(id.index as usize)?;
        self.rigs.get(i).filter(|r| r.id == id).map(|_| i)
    }

    #[doc(hidden)]
    pub fn feedback(&mut self, id: InstanceId, delta: f32, water: bool) -> Option<Feedback> {
        let i = self.index(id)?;
        let r = &mut self.rigs[i];
        r.feedback.age += delta;
        r.feedback.water = water;
        Some(r.feedback)
    }

    /// The swimmers a Jump pushed in this frame, each said once.
    #[doc(hidden)]
    pub fn pushed(&mut self) -> Vec<InstanceId> {
        let pushed = std::mem::take(&mut self.pushes);
        for &id in &pushed {
            if let Some(i) = self.index(id) { self.rigs[i].pushed = None; }
        }
        pushed
    }

    fn remove(&mut self, id: InstanceId) {
        let Some(i) = self.index(id) else { return };
        self.unwatch_root(i);
        self.slots[id.index as usize] = usize::MAX;
        let rig = self.rigs.swap_remove(i);
        self.translation.removed(i);
        self.holders[rig.holder.index as usize] -= 1;
        if let Some(other) = self.rigs.get(i) { self.slots[other.id.index as usize] = i; }
    }

    #[doc(hidden)]
    pub fn add_holder(&mut self, holder: InstanceId) {
        let i = holder.index as usize;
        if self.holders.len() <= i { self.holders.resize(i + 1, 0); }
        self.holders[i] += 1;
    }

    #[doc(hidden)]
    pub fn invalidate_holder(&mut self, state: &State, holder: Option<InstanceId>) {
        let Some(holder) = holder.filter(|id| self.holders.get(id.index as usize).is_some_and(|&n| n != 0)) else { return };
        let Some(instance) = state.dom.get(holder) else { return };
        for &child in &instance.children {
            if let Some(i) = self.index(child) { self.rigs[i].settings_dirty = true; }
        }
    }

    #[doc(hidden)]
    pub fn update_input(&mut self, state: &mut State, id: InstanceId, root: InstanceId, machine: u8, walk: WalkInput, can_support: bool) -> bool {
        let Some(index) = self.index(id) else { return false };
        let rig = &mut self.rigs[index];
        if rig.settings_dirty || rig.drive.root != root || state.dom.at(id).parent != Some(rig.holder) { return false; }
        rig.onset = false;
        rig.pair_speed = None;
        if rig.drive.state != machine || rig.drive.walk != walk || rig.drive.can_support != can_support {
            if rig.drive.state != machine {
                rig.change_state(machine);
            }
            rig.drive.state = machine;
            rig.drive.can_support = can_support;
            rig.drive.walk = walk;
            rig.input_frame = state.sched.frame;
            rows::wake(state, root);
        }
        true
    }

    /// Takes whether Humanoid `id` is in the own character of this client's player ([`translation::Groups::follow`]).
    #[doc(hidden)]
    pub fn follow(&mut self, id: InstanceId, own: bool) {
        if let Some(i) = self.index(id) { self.rigs[i].sensor.pair_margin = self.translation.follow(i, own); }
    }

    #[doc(hidden)]
    pub fn release(&mut self, state: &mut State, id: InstanceId) {
        if let Some(i) = self.index(id) {
            rows::wake(state, self.rigs[i].drive.root);
            self.remove(id);
        }
    }
}
