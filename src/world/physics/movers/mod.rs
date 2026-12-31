//! Mover constraints and BodyMovers. Properties and attachment frames are resolved on writes;
//! the solver sees a dense list of installed drives and the current assembly layout.
#[doc(hidden)]
pub mod activity;
#[doc(hidden)]
pub mod alignment;
#[doc(hidden)]
pub mod axes {
    pub use r_engine_kinds::world::physics::movers::axes::*;
    #[doc(hidden)]
    pub mod in_engine;
    #[allow(unused_imports)]
    pub(crate) use crate::world::physics::movers::axes::in_engine::Limit;
    #[allow(unused_imports)]
    pub(crate) use r_engine_solver::world::physics::rows::Row;
}
#[doc(hidden)]
pub mod forces;
#[doc(hidden)]
pub mod properties {
    pub use r_engine_kinds::world::physics::movers::properties::*;
    #[doc(hidden)]
    pub mod in_engine;
    #[allow(unused_imports)]
    pub(crate) use crate::world::physics::movers::properties::in_engine::Props;
}
#[doc(hidden)]
pub mod registry;
#[doc(hidden)]
pub mod rocket;
#[doc(hidden)]
pub mod startup;
#[doc(hidden)]
pub mod velocity;

use crate::State;
use super::rows::{self, BodyChange, Connection, Row, Source, Step};
use alignment::{Alignment, Gyro};
use axes::Pair;
use forces::Force;
use properties::Props;
use registry::{Movers, Registry};
use rocket::{Flight, Rocket};
use velocity::Velocity;

#[doc(hidden)]
pub use r_engine_kinds::world::physics::movers::in_kinds;
use in_kinds::Kind;

#[doc(hidden)]
pub enum Drive { Velocity(Velocity), Alignment(Alignment), Gyro(Gyro), Force(Force), Rocket(Rocket) }

impl Drive {
    fn sampled_drive(&self, kind: Kind) -> bool {
        // Studio 0.751, api_align_clock: a cube starting a turn takes 0.87844 of
        // the first fine step's command, with the same carry as BodyPosition.
        kind.sampled_drive() || matches!(self, Self::Alignment(a) if a.turns_alone())
    }

    fn read(kind: Kind, p: &Props<'_>) -> Self {
        match kind {
            Kind::LinearVelocity | Kind::AngularVelocity | Kind::BodyVelocity | Kind::BodyAngularVelocity => Self::Velocity(Velocity::read(kind, p)),
            Kind::AlignPosition | Kind::AlignOrientation | Kind::BodyPosition => Self::Alignment(Alignment::read(kind, p)),
            Kind::BodyGyro => Self::Gyro(Gyro::read(p)),
            Kind::RocketPropulsion => Self::Rocket(Rocket::read(p)),
            _ => Self::Force(Force::read(kind, p)),
        }
    }

    fn emit(&mut self, step: &Step<'_>, rows: &mut Vec<Row>, pair: Pair, dt: f32, flight: &mut Flight) -> bool {
        let first = rows.len();
        let driven = match self {
            Self::Velocity(v) => {
                v.emit(step, rows, pair, dt);
                rows[first..].iter().any(|row| row.target != 0.0)
            }
            Self::Alignment(a) => a.emit(step, rows, pair, dt),
            Self::Gyro(g) => g.emit(step, rows, pair, dt),
            Self::Force(f) => {
                f.emit(rows, pair, dt);
                false
            }
            Self::Rocket(r) => return r.emit(step, rows, pair, dt, flight),
        };
        if driven {
            for row in &mut rows[first..] { row.driven = true; }
        }
        false
    }
}

impl Source for Movers {
    fn active(&self) -> bool { !self.borrow().activity.awake.is_empty() }

    fn bodies_changed(&mut self, step: &Step<'_>, changes: &[BodyChange]) {
        self.borrow_mut().bodies_changed(step, changes);
    }

    fn connections(&mut self, _step: &Step<'_>, out: &mut Vec<Connection>) {
        out.extend(self.borrow().connections().map(|(_, connection)| connection));
    }

    fn emit(&mut self, step: &Step<'_>, rows: &mut Vec<Row>) {
        let mut registry = self.borrow_mut();
        let Registry { entries, activity, check_reached, feedback_rows, reached, carried, .. } = &mut *registry;
        let source_start = rows.len();
        for &index in &activity.awake {
            let entry = &mut entries[index];
            let [Some(a), b] = entry.membership.bodies else { continue };
            let cadence = step.cadence(if step.awake(a) { a } else { b.unwrap_or(a) });
            if !cadence.first_slice { continue; }
            let Some(pair) = entry.binding.resolve(step, entry.membership.bodies) else { continue };
            if matches!(entry.drive, Drive::Rocket(_)) && !entry.flight.reached && entry.flight.check_after_frame(step.state.sched.frame) {
                check_reached.push((index, entry.id));
            }
            let first = rows.len();
            if entry.drive.emit(step, rows, pair, cadence.dt, &mut entry.flight) {
                reached.push(entry.id);
            }
            let emitted = &mut rows[first..];
            // "If true, the physics solver reacts as quickly as possible to complete the alignment." (Roblox's reference,
            // RigidityEnabled): a part must not fall asleep on the way there.
            if matches!(&entry.drive, Drive::Alignment(align) if align.rigid)
                && emitted.iter().any(|row| row.position_target.is_some_and(|speed| speed.abs() > super::sleep::LINEAR)) {
                carried.extend(entry.membership.bodies.into_iter().flatten());
            }
            let feedback = if let Some(startup) = &mut entry.startup {
                startup.apply(step, pair, cadence.dt, emitted, matches!(entry.drive, Drive::Velocity(_)))
            } else if let Drive::Alignment(align) = &mut entry.drive && !align.rigid
                && let Some(previous) = &mut align.twist_impulse {
                if emitted.len() < 2 { *previous = 0.0; }
                emitted.len() >= 2
            } else { false };
            if feedback { feedback_rows.push((index, first - source_start, emitted.len())); }
            for row in &mut rows[first..] { row.mechanism = Some(entry.id); }
        }
    }

    fn carried(&mut self, keep: &mut dyn FnMut(rows::BodyId)) {
        for id in self.borrow_mut().carried.drain(..) { keep(id); }
    }

    fn solved(&mut self, rows: &[Row]) {
        if rows.is_empty() { return; }
        let mut registry = self.borrow_mut();
        let Registry { entries, feedback_rows, .. } = &mut *registry;
        for (index, first, len) in feedback_rows.drain(..) {
            let entry = &mut entries[index];
            let solved = &rows[first..first + len];
            if let Some(startup) = &mut entry.startup {
                startup.solved(solved);
            } else if let Drive::Alignment(align) = &mut entry.drive {
                align.twist_impulse = Some(solved[0].impulse.hypot(solved[1].impulse));
            }
        }
    }

    fn end_frame(&mut self, state: &mut State) {
        self.borrow_mut().publish(state);
    }
}

