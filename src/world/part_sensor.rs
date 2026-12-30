//! ControllerPartSensor (https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor): "outputs data about another
//! BasePart based on Humanoid floor and ladder detection logic". A ControllerManager works its sensor's outputs out from where the
//! parts are before each step ([`refresh`]). For a script that reads one they are only worked out again when the sensor's own
//! inputs changed since the last time ([`on_read`]). With UpdateType Manual "the output properties will never change. Instead, you
//! can write your own scripts to set the output properties as you like". UpdateType is not one of those inputs: a sensor that was
//! worked out before it went Manual keeps what a script wrote once it is OnRead again, and one that never was looks then
//! (recordings parity-server/docs_sensor_update_type/2026-12-17-111012-60e89f and physics-probes/eng-phys/sensor_reads/2026-12-17-094229-780965).
//!
//! A floor sensor casts its parent part's footprint down the world, at most SearchDistance from its bottom. A ladder sensor
//! casts rays along its parent's forward vector and senses a TrussPart, or rungs with openings under them ([`rungs`]). The reference
//! gives neither the rays nor the spacing; they are measured. With nothing sensed, HitNormal is the world's up (Studio 0.751).
use std::hash::{Hash, Hasher};
use glam::{Affine3A, Vec2, Vec3};
use rustc_hash::FxHasher;
use crate::{Engine, InstanceId, Value};
use super::{frame, joints, query, world_cframe, world_root_of};

#[doc(hidden)]
pub use r_engine_kinds::world::part_sensor::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::world::part_sensor::in_engine;
#[doc(hidden)]
pub mod in_anim;
use in_kinds::Inputs;
pub(crate) use in_engine::Names;

/// The share of its part's width and depth that a floor sensor's footprint covers, and of its half height that it starts under the centre.
const FOOTPRINT: f32 = 0.95;
/// How much wider that footprint is on each side (studs), and how far its nose reaches ahead of it, as a share of its own half depth
/// ([`outline`]).
const MARGIN: f32 = 0.01;
const NOSE: f32 = 0.5;
/// Under a part that leans: the share of its half width and depth that counts, and how much less of its half height (studs).
const SIDE: f32 = 0.955;
const HEEL: f32 = 0.2;

/// A ladder sensor's rays: how many share the part's height, the height over its centre (studs) that they are counted from, the lowest
/// one, and the highest place one may be at, as a share of the part's height and in studs.
const HEIGHT_RAYS: f32 = 21.0;
const RAY_ORIGIN: f32 = 0.3;
const LOWEST_RAY: i32 = -20;
const TOP: f32 = 0.4;
const HIGHEST: f32 = 2.75;
/// How many SearchDistances from its part's centre a ladder sensor's rays reach, whatever the part's size (Studio 0.751, recording
/// physics-probes/eng-phys/sensor_ladder_reach/2026-12-17-084917-f623fc: five sizes and four distances, to 0.05 studs).
const REACH: f32 = 1.5;
/// The highest ray that may be the first to meet a hold that is no truss, and how many must pass under a single hold.
const HIGHEST_FIRST_RAY: i32 = -4;
const OPEN_RAYS: i32 = 3;
/// The highest place (studs from the centre) another hold may start at, and the lowest one that the top of a hold may be at.
const HIGHEST_HOLD: f32 = 1.1;
const DEEPEST_HOLD: f32 = -2.9;

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Sensed {
    #[doc(hidden)]
    pub part: InstanceId,
    #[doc(hidden)]
    pub point: Vec3,
    #[doc(hidden)]
    pub normal: Vec3,
}

fn inputs(engine: &Engine, names: &Names, sensor: InstanceId) -> Inputs {
    let r = &engine.reflection;
    let state = engine.state.borrow();
    let distance = match state.dom.raw_get(sensor, names.distance) {
        Some(Value::Number(n)) if n.is_finite() => n.max(0.0) as f32,
        _ => 0.0,
    };
    let mode = state.dom.raw_get(sensor, names.mode).and_then(Value::as_enum);
    let Some(part) = state.dom.parent_of(sensor).filter(|&part| r.class(state.dom.at(part).class).is_a(names.part)) else {
        return Inputs { part: None, world: None, at: Affine3A::IDENTITY, half: Vec3::ZERO, distance, mode, group: 0 };
    };
    let group = match state.dom.raw_get(part, names.group) {
        Some(Value::String(group)) => {
            let mut hasher = FxHasher::default();
            group.as_bytes().hash(&mut hasher);
            hasher.finish()
        }
        _ => 0,
    };
    Inputs { part: Some(part), world: world_root_of(&state, r, names.world, part), at: world_cframe(&state, engine, part),
        half: state.dom.raw_get(part, names.size).and_then(frame::vector_of).map_or(Vec3::ONE, |size| size * 0.5), distance, mode, group }
}

fn work_out(engine: &Engine, names: &Names, sensor: InstanceId, from: Inputs) {
    store(engine, names, sensor, sense(engine, names, sensor));
    names.worked.borrow_mut().insert(sensor, from);
}

/// The outputs as a script reads them. Studio 0.751 (recording physics-probes/eng-phys/sensor_reads/2026-12-17-094229-780965, three
/// sessions) works them out again only after SearchDistance or SensorMode took another value, the sensor's part moved, or UpdateType
/// went back to OnRead: a floor made, moved or destroyed under a sensor that has been read is not noticed, whatever frames pass.
/// That another parent, size or CollisionGroup of its part counts as well is r-engine's own. A sensor that never had a part has
/// nothing to work out: what a script wrote to it stays (0.751, tools/parity/probes/studio_property_corners.luau).
#[doc(hidden)]
pub fn on_read(engine: &Engine, names: &Names, sensor: InstanceId) {
    let manual = engine.state.borrow().dom.raw_get(sensor, names.update).and_then(Value::as_enum) == Some(names.manual);
    if manual { return; }
    let now = inputs(engine, names, sensor);
    match names.worked.borrow().get(&sensor) {
        Some(before) if *before == now => return,
        None if now.part.is_none() => return,
        _ => {}
    }
    work_out(engine, names, sensor, now);
}

/// On a server a sensor that nothing has read yet works its outputs out before a step: one made some frames before its floor does
/// not find that floor when it is first read, and one whose floor is made in the frame it is made in does (the same recording). On
/// a client the first read works them out, however many frames before it the floor was made (Studio 0.751, an anchored part's
/// sensor; tools/parity/probes/studio_physics_sensor_reads.luau).
#[doc(hidden)]
pub fn before_step(engine: &Engine, names: &Names) {
    if !engine.options.server() { return; }
    let count = engine.state.borrow().dom.tracked_count(names.sensor);
    if count == 0 { return; }
    let mut fresh = names.fresh.borrow_mut();
    fresh.clear();
    {
        let state = engine.state.borrow();
        let worked = names.worked.borrow();
        if let Some(slots) = state.dom.tracked_slots(names.sensor) {
            fresh.extend(slots.iter().filter_map(|&slot| state.dom.id_at_slot(slot)).filter(|sensor| !worked.contains_key(sensor)));
        }
    }
    for &sensor in fresh.iter() { on_read(engine, names, sensor); }
    let mut worked = names.worked.borrow_mut();
    if worked.len() > count * 2 + 16 {
        let state = engine.state.borrow();
        worked.retain(|&sensor, _| state.dom.get(sensor).is_some());
    }
}

/// What the sensor's outputs say, worked out first unless its UpdateType is Manual.
#[doc(hidden)]
pub fn refresh(engine: &Engine, names: &Names, sensor: InstanceId) -> Option<Sensed> {
    let manual = engine.state.borrow().dom.raw_get(sensor, names.update).and_then(Value::as_enum) == Some(names.manual);
    if !manual { work_out(engine, names, sensor, inputs(engine, names, sensor)); }
    let state = engine.state.borrow();
    let part = state.dom.raw_get(sensor, names.sensed_part).and_then(Value::as_instance).filter(|&part| state.dom.get(part).is_some())?;
    let normal = state.dom.raw_get(sensor, names.hit_normal).and_then(frame::vector_of)?;
    Some(Sensed { part, point: frame::affine_of(state.dom.raw_get(sensor, names.hit_frame)).translation.into(), normal: normal.try_normalize()? })
}

fn store(engine: &Engine, names: &Names, sensor: InstanceId, sensed: Option<Sensed>) {
    let mut state = engine.state.borrow_mut();
    let material = sensed.and_then(|hit| state.dom.raw_get(hit.part, names.material).and_then(Value::as_enum)).unwrap_or(names.air);
    let values = [sensed.map_or(Value::Nil, |hit| Value::Instance(hit.part)),
        frame::cframe_value(&Affine3A::from_translation(sensed.map_or(Vec3::ZERO, |hit| hit.point))),
        frame::vector_value(sensed.map_or(Vec3::Y, |hit| hit.normal)), Value::EnumItem(material)];
    let hooks = engine.hooks.borrow();
    for (name, value) in names.outputs().into_iter().zip(values) {
        crate::instance::raw_set(&mut state, &engine.reflection, &hooks, sensor, name, value);
    }
}

/// The world a part is in, where it is there and half its size; `filter` then sees what it collides with outside its assembly.
fn around(engine: &Engine, names: &Names, filter: &mut query::Filter, part: InstanceId) -> Option<(InstanceId, Affine3A, Vec3)> {
    let r = &engine.reflection;
    let (world, at, half, group) = {
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        let world = world_root_of(state, r, names.world, part)?;
        // (a humanoid's own assembly is not its floor)
        filter.leave_out(&joints::assembly_parts(state, r, part));
        let half = state.dom.raw_get(part, names.size).and_then(frame::vector_of).map_or(Vec3::ONE, |size| size * 0.5);
        let group = match state.dom.raw_get(part, names.group) {
            Some(Value::String(group)) => group.clone(),
            _ => "Default".into(),
        };
        (world, world_cframe(state, engine, part), half, group)
    };
    filter.collide_as(engine, world, group.as_bytes());
    Some((world, at, half))
}

fn sense(engine: &Engine, names: &Names, sensor: InstanceId) -> Option<Sensed> {
    let mut filter = names.filter.borrow_mut();
    let (part, distance, ladder, classic) = {
        let state = engine.state.borrow();
        let part = state.dom.parent_of(sensor).filter(|&part| engine.reflection.class(state.dom.at(part).class).is_a(names.part))?;
        let number = |name| match state.dom.raw_get(sensor, name) {
            Some(Value::Number(n)) if n.is_finite() => n.max(0.0) as f32,
            _ => 0.0,
        };
        let mode = state.dom.raw_get(sensor, names.mode).and_then(Value::as_enum);
        let ladder = mode.is_some() && names.ladder.contains(&mode);
        let classic = mode.is_some() && mode == names.classic_floor;
        (part, number(names.distance), ladder, classic)
    };
    let (world, at, half) = around(engine, names, &mut filter, part)?;
    let cast = |origin: Vec3, direction: Vec3| query::probe_ray(engine, world, &filter, origin, direction);
    if ladder {
        rungs(&at, half, distance, cast, |part| names.truss.is_some() && names.truss == engine.state.borrow().dom.get(part).map(|part| part.class))
    } else if classic {
        classic_floor(&at, half, distance, cast)
    } else {
        floor(&at, half, distance, |frame, corners, direction| query::probe_level(engine, world, &filter, frame, corners, direction))
    }.map(|hit| Sensed { part: hit.part, point: hit.position, normal: hit.normal })
}

/// The floor a GroundController finds by itself when its manager names no GroundSensor: ClassicFloor's rays, down to [`UNAIDED`] times
/// `offset` (its GroundOffset) and half the root's height under the root's centre, and not quite to there. One that `stood` on a
/// floor at the step before keeps it down to [`KEPT`] times `offset` and [`UNAIDED`] times half the height (Studio 0.751, three
/// sessions of our own automation tool: roots 1, 2 and 4 high with offsets 0.5, 1, 3 and 5). A sensor in the root that
/// the manager doesn't name changes nothing, and the rays go down the world whatever the UpDirection. Studio 0.751,
/// tools/parity/probes/ground_without_sensor.luau and studio_physics_ground_reach.luau. Under a root that leans the lowest corner of
/// the rays' box gives how far they reach; which of them starts there is not measured, so all of them do.
#[doc(hidden)]
pub fn unaided(engine: &Engine, names: &Names, root: InstanceId, offset: f32, stood: bool) -> Option<Sensed> {
    let mut filter = names.filter.borrow_mut();
    let (world, at, half) = around(engine, names, &mut filter, root)?;
    let rot: glam::Mat3 = at.matrix3.into();
    let under = (rot.transpose() * Vec3::Y).abs().dot(half) * CLASSIC;
    let tall = half_height(&rot, half, Vec3::Y);
    let reach = f64::from(if stood { KEPT } else { UNAIDED } * offset.max(0.0) + UNAIDED * tall) - f64::from(tall * CLASSIC);
    let hit = below(&at, half, under, reach as f32 + LIFT, |origin, direction| query::probe_ray(engine, world, &filter, origin, direction))?;
    // (from the height the rays start at in single precision, as a client has it: 24 of 24 edges, tools/parity/probes/ground_controller_rise.luau)
    let fallen = f64::from(at.translation.y - under) - f64::from(hit.position.y);
    (fallen < reach).then_some(Sensed { part: hit.part, point: hit.position, normal: hit.normal })
}

/// How far over its start a floor sensor's footprint is cast from, so that a floor right at the start is met.
const LIFT: f32 = 1e-3;

/// The highest place under the part's footprint: "It currently always senses along the negative up vector of the world." Studio
/// 0.751 (recordings physics-probes/eng-phys/fit_floors/2026-12-17-070010-157f15 and sensor_floor_distance/2026-12-17-060246-59c828):
/// the part's [`outline`] is cast for SearchDistance, and the hit is at the place nearest under its centre.
/// A floor right at the start of the cast is found and one right at its end is not, which the two recordings only agree on when
/// the heights are compared with more digits than a part's place has.
fn floor(at: &Affine3A, half: Vec3, distance: f32, cast: impl Fn(&Affine3A, &[Vec2; 5], Vec3) -> Option<query::Hit>) -> Option<query::Hit> {
    let under = depth(&at.matrix3.into(), half);
    let back = Vec3::from(at.matrix3.z_axis).with_y(0.0).normalize_or(Vec3::Z);
    let start = f64::from(at.translation.y) - under;
    let from = Vec3::from(at.translation).with_y(start as f32 + LIFT);
    let frame = Affine3A::from_mat3_translation(glam::Mat3::from_cols(Vec3::Y.cross(back), Vec3::Y, back), from);
    // (cast a little further than it may find, so that what `fallen` allows at the end is met at all)
    let hit = cast(&frame, &outline(half), Vec3::NEG_Y * (distance + LIFT * 3.0)).filter(|hit| hit.normal.y > 0.0)?;
    let fallen = if hit.normal.y >= 1.0 - 1e-5 { start - f64::from(hit.position.y) } else { f64::from(hit.distance - LIFT) };
    (fallen >= 0.0 && fallen < f64::from(distance)).then_some(hit)
}

/// A floor sensor's footprint seen from above, in its part's X and Z: a rectangle [`FOOTPRINT`] of the part's width and depth and
/// [`MARGIN`] wider, and a triangle on its front edge that comes to a point. Studio 0.751, recording
/// physics-probes/eng-phys/sensor_floor_front/2026-12-17-082934-77940b: this gives each of its 9,065 places, under parts 1 to 4 wide
/// and 1 to 3 deep, and tools/parity/probes/studio_physics_sensor_floor_places.luau and _reach.luau agree, under parts from half a
/// stud to 8 studs wide or deep.
fn outline(half: Vec3) -> [Vec2; 5] {
    let [wide, deep] = [half.x, half.z].map(|half| half * FOOTPRINT + MARGIN);
    [Vec2::new(-wide, deep), Vec2::new(wide, deep), Vec2::new(wide, -deep), Vec2::new(0.0, -deep * (1.0 + NOSE)), Vec2::new(-wide, -deep)]
}

/// How far under its part's centre a floor sensor starts: at [`FOOTPRINT`] of the part's half height along its own Y axis, or under
/// a part that leans at the lowest corner of a box [`SIDE`] of its width and depth and [`HEEL`] shorter downwards than that, when
/// that corner is lower. Studio 0.751 gives no rule; this one gives each start to 0.05 studs in the recordings
/// physics-probes/eng-phys/sensor_floor_lean/2026-12-17-094229-5fd714 (parts 2 x 2 x 1 and 2 x 4 x 1 leaning 30 to 90 degrees about Z
/// and about X) and fit_floors/2026-12-17-070010-157f15 (0 to 60 degrees). Other sizes and leans about two axes are not measured.
fn depth(rot: &glam::Mat3, half: Vec3) -> f64 {
    let along = (rot.transpose() * Vec3::Y).abs();
    let upright = f64::from(half.y) * f64::from(along.y) * f64::from(FOOTPRINT);
    upright.max(f64::from(SIDE * (half.x * along.x + half.z * along.z) + (FOOTPRINT * half.y - HEEL) * along.y))
}

/// The share of its part's box that a ClassicFloor sensor's rays start at the bottom of.
const CLASSIC: f32 = 0.8;
/// How far under its root's centre a GroundController without a sensor finds a floor, over its GroundOffset and half its root's height.
const UNAIDED: f32 = 1.4;
/// What takes the place of [`UNAIDED`] for the GroundOffset once it stands on one.
const KEPT: f32 = 1.8;

/// ClassicFloor looks down along seven rays of SearchDistance: under the centre, the front and the back, and the four corners of the
/// part's box at [`CLASSIC`] of its size, and a floor right where a ray starts or ends isn't found (Studio 0.751, recording
/// physics-probes/eng-phys/sensor_classic/2026-12-17-073552-1213a3, of a part 2 x 2 x 1). Which ray's floor it reports when they differ
/// is r-engine's own: the highest.
fn classic_floor(at: &Affine3A, half: Vec3, distance: f32, cast: impl Fn(Vec3, Vec3) -> Option<query::Hit>) -> Option<query::Hit> {
    below(at, half, half_height(&at.matrix3.into(), half, Vec3::Y) * CLASSIC, distance, cast).filter(|hit| hit.distance < distance - LIFT)
}

/// The highest place that ClassicFloor's seven rays meet, from `under` below the part's centre down `length`.
fn below(at: &Affine3A, half: Vec3, under: f32, length: f32, cast: impl Fn(Vec3, Vec3) -> Option<query::Hit>) -> Option<query::Hit> {
    let back = Vec3::from(at.matrix3.z_axis).with_y(0.0).normalize_or(Vec3::Z);
    let (right, from) = (Vec3::Y.cross(back), Vec3::from(at.translation) - Vec3::Y * under);
    [(0.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter()
        .filter_map(|(x, z)| cast(from + (right * (x * half.x) + back * (z * half.z)) * CLASSIC, Vec3::NEG_Y * length))
        .filter(|hit| hit.normal.y > 0.0 && hit.distance > LIFT)
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
}

/// How far a part's bottom is taken to be under its centre: half its size along whichever of its axes is nearest `up`.
#[doc(hidden)]
pub fn half_height(rot: &glam::Mat3, half: Vec3, up: Vec3) -> f32 {
    let along = rot.transpose() * up;
    half[along.abs().max_position()]
}

/// "It currently always senses along the forward vector of its parent BasePart": from the lowest ray up, what neighbouring rays meet is
/// a hold. The lowest hold is a ladder at once when it is a truss. Two holds are one with any opening between them, and so is a single
/// hold with openings under and over it, but for a hold too far up or down; the hit is then the highest place met.
/// LadderSearchHeight and LadderSearchOffset change nothing. Studio 0.751, recordings physics-probes/eng-phys/fit_ladders/2026-12-17-070010-bcacd6
/// and sensor_ladder_extent/2026-12-17-060246-644db4: this gives all of their 750 places. The normal reported is the way back
/// along the rays, not the surface's own, and a part turned from a truss or from rungs finds them while its rays meet them
/// (ladder_turn/2026-12-17-101753-352ea5: turned 0 to 24 degrees, and trusses of other widths and distances).
fn rungs(at: &Affine3A, half: Vec3, distance: f32, cast: impl Fn(Vec3, Vec3) -> Option<query::Hit>, truss: impl Fn(InstanceId) -> bool) -> Option<query::Hit> {
    let forward = (-Vec3::from(at.matrix3.z_axis)).with_y(0.0).try_normalize()?;
    let cast = |origin: Vec3, direction: Vec3| cast(origin, direction)
        .filter(|hit| hit.normal.y.abs() <= 0.5).map(|hit| query::Hit { normal: -forward, ..hit });
    let origin = Vec3::from(at.translation);
    let spacing = half.y * 2.0 / HEIGHT_RAYS;
    if spacing <= 0.0 { return None; }
    let top = (((half.y * 2.0 * TOP).min(HIGHEST) - RAY_ORIGIN) / spacing).floor() as i32;
    let mut highest: Option<(i32, f32, query::Hit)> = None;
    let (mut alone, mut open, mut climbable) = (true, false, false);
    for ray in LOWEST_RAY..=top {
        let height = RAY_ORIGIN + ray as f32 * spacing;
        let hit = cast(origin + Vec3::Y * height, forward * (distance * REACH));
        match (hit, highest) {
            (None, Some((below, reached, _))) if below == ray - 1 => climbable |= alone && open && reached >= DEEPEST_HOLD,
            (None, _) => {}
            (Some(hit), below) => {
                match below {
                    None if truss(hit.part) => return Some(hit).filter(|_| height <= HIGHEST_HOLD),
                    None if ray > HIGHEST_FIRST_RAY => return None,
                    None => open = ray - LOWEST_RAY >= OPEN_RAYS,
                    Some((last, ..)) if last < ray - 1 => (alone, open) = (false, height <= HIGHEST_HOLD),
                    Some(_) => {}
                }
                climbable |= !alone && open && height >= DEEPEST_HOLD;
                highest = Some((ray, height, hit));
            }
        }
    }
    highest.filter(|_| climbable).map(|(.., hit)| hit)
}
