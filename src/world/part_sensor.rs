//! ControllerPartSensor (https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor): "outputs data about another
//! BasePart based on Humanoid floor and ladder detection logic". A ControllerManager works its sensor's outputs out from where the
//! parts are before each step ([`refresh`]). For a script that reads one they are only worked out again when the sensor's own
//! inputs changed since the last time ([`on_read`]). With UpdateType Manual "the output properties will never change. Instead, you
//! can write your own scripts to set the output properties as you like".
//!
//! A floor sensor casts its parent part's footprint down the world, at most SearchDistance from its bottom. A ladder sensor
//! casts rays along its parent's forward vector and senses a TrussPart, or rungs with openings under them ([`rungs`]). The reference
//! gives neither the rays nor the spacing; they are measured. With nothing sensed, HitNormal is the world's up (Studio 0.751).
use std::{cell::RefCell, hash::{Hash, Hasher}, rc::Rc};
use glam::{Affine3A, Vec3};
use rustc_hash::{FxHashMap, FxHasher};
use crate::{Engine, InstanceId, NameId, Value, lua::convert, reflection::EnumItemId, services::getter};
use super::{frame, joints, query, world_cframe, world_root_of};

/// The share of its part's width and depth that a floor sensor's footprint covers, and of its half height that it starts under the centre.
const FOOTPRINT: f32 = 0.95;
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
pub(crate) struct Sensed {
    pub part: InstanceId,
    pub point: Vec3,
    pub normal: Vec3,
}

/// What a sensor's outputs are worked out from besides the parts around it: its part, where that is, and its own properties.
#[derive(Clone, Copy, PartialEq)]
struct Inputs {
    part: Option<InstanceId>,
    world: Option<InstanceId>,
    at: Affine3A,
    half: Vec3,
    distance: f32,
    mode: Option<EnumItemId>,
    group: u64,
}

pub(crate) struct Names {
    sensed_part: NameId,
    hit_frame: NameId,
    hit_normal: NameId,
    sensed_material: NameId,
    material: NameId,
    group: NameId,
    size: NameId,
    distance: NameId,
    mode: NameId,
    update: NameId,
    changed: NameId,
    manual: EnumItemId,
    ladder: [Option<EnumItemId>; 2],
    classic_floor: Option<EnumItemId>,
    air: EnumItemId,
    part: crate::ClassId,
    truss: Option<crate::ClassId>,
    world: crate::ClassId,
    sensor: crate::ClassId,
    filter: RefCell<query::Filter>,
    /// What each sensor's outputs were last worked out from
    worked: RefCell<FxHashMap<InstanceId, Inputs>>,
    /// The sensors a step finds that nothing has worked out yet
    fresh: RefCell<Vec<InstanceId>>,
}

impl Names {
    fn new(r: &crate::Reflection) -> Option<Self> {
        let name = |text| r.name_id(text);
        Some(Self { sensed_part: name("SensedPart")?, hit_frame: name("HitFrame")?, hit_normal: name("HitNormal")?, sensed_material: name("SensedMaterial")?,
            material: name("Material")?, group: name("CollisionGroup")?, size: name("Size")?, distance: name("SearchDistance")?,
            mode: name("SensorMode")?, update: name("UpdateType")?,
            changed: name("OnSensorOutputChanged")?, manual: r.enum_item("SensorUpdateType", "Manual")?,
            ladder: ["Ladder", "ClassicLadder"].map(|item| r.enum_item("SensorMode", item)), classic_floor: r.enum_item("SensorMode", "ClassicFloor"), air: r.enum_item("Material", "Air")?,
            part: r.class_id("BasePart")?, truss: r.class_id("TrussPart"), world: r.class_id("WorldRoot")?, sensor: r.class_id("ControllerPartSensor")?,
            filter: RefCell::default(), worked: RefCell::default(), fresh: RefCell::default() })
    }

    pub fn class(&self) -> crate::ClassId { self.sensor }

    fn outputs(&self) -> [NameId; 4] { [self.sensed_part, self.hit_frame, self.hit_normal, self.sensed_material] }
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
/// That another parent, size or CollisionGroup of its part counts as well is r-engine's own.
fn on_read(engine: &Engine, names: &Names, sensor: InstanceId) {
    let manual = engine.state.borrow().dom.raw_get(sensor, names.update).and_then(Value::as_enum) == Some(names.manual);
    if manual { return; }
    let now = inputs(engine, names, sensor);
    if names.worked.borrow().get(&sensor) == Some(&now) { return; }
    work_out(engine, names, sensor, now);
}

/// A sensor that nothing has read yet works its outputs out before a step: one made some frames before its floor does not find
/// that floor when it is first read, and one whose floor is made in the frame it is made in does (the same recording).
pub(crate) fn before_step(engine: &Engine, names: &Names) {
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
pub(crate) fn refresh(engine: &Engine, names: &Names, sensor: InstanceId) -> Option<Sensed> {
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

fn sense(engine: &Engine, names: &Names, sensor: InstanceId) -> Option<Sensed> {
    let r = &engine.reflection;
    let mut filter = names.filter.borrow_mut();
    let (world, at, half, distance, ladder, classic, group) = {
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        let part = state.dom.parent_of(sensor).filter(|&part| r.class(state.dom.at(part).class).is_a(names.part))?;
        let world = world_root_of(state, r, names.world, part)?;
        // (a humanoid's own assembly is not its floor)
        filter.leave_out(&joints::assembly_parts(state, r, part));
        let number = |name| match state.dom.raw_get(sensor, name) {
            Some(Value::Number(n)) if n.is_finite() => n.max(0.0) as f32,
            _ => 0.0,
        };
        let half = state.dom.raw_get(part, names.size).and_then(frame::vector_of).map_or(Vec3::ONE, |size| size * 0.5);
        let mode = state.dom.raw_get(sensor, names.mode).and_then(Value::as_enum);
        let ladder = mode.is_some() && names.ladder.contains(&mode);
        let classic = mode.is_some() && mode == names.classic_floor;
        let group = match state.dom.raw_get(part, names.group) {
            Some(Value::String(group)) => group.clone(),
            _ => "Default".into(),
        };
        (world, world_cframe(state, engine, part), half, number(names.distance), ladder, classic, group)
    };
    filter.collide_as(engine, world, group.as_bytes());
    let cast = |origin: Vec3, direction: Vec3| query::probe_ray(engine, world, &filter, origin, direction);
    if ladder {
        rungs(&at, half, distance, cast, |part| names.truss.is_some() && names.truss == engine.state.borrow().dom.get(part).map(|part| part.class))
    } else if classic {
        classic_floor(&at, half, distance, cast)
    } else {
        floor(&at, half, distance, |frame, size, direction| query::probe_box(engine, world, &filter, frame, size, direction))
    }.map(|hit| Sensed { part: hit.part, point: hit.position, normal: hit.normal })
}

/// How far over its start a floor sensor's box is cast from, so that a floor right at the start is met, and how much wider the box
/// is, so that one touching its side is.
const LIFT: f32 = 1e-3;

/// The highest place under the part's footprint: "It currently always senses along the negative up vector of the world." Studio
/// 0.751 (recordings physics-probes/eng-phys/fit_floors/2026-12-17-070010-157f15 and sensor_floor_distance/2026-12-17-060246-59c828):
/// the part's box is cast, a twentieth smaller each way, for SearchDistance, and the hit is at the place nearest under its centre.
/// A floor right at the start of the cast is found and one right at its end is not, which the two recordings only agree on when
/// the heights are compared with more digits than a part's place has.
fn floor(at: &Affine3A, half: Vec3, distance: f32, cast: impl Fn(&Affine3A, Vec3, Vec3) -> Option<query::Hit>) -> Option<query::Hit> {
    let under = depth(&at.matrix3.into(), half);
    let back = Vec3::from(at.matrix3.z_axis).with_y(0.0).normalize_or(Vec3::Z);
    let start = f64::from(at.translation.y) - under;
    let from = Vec3::from(at.translation).with_y(start as f32 + LIFT);
    let frame = Affine3A::from_mat3_translation(glam::Mat3::from_cols(Vec3::Y.cross(back), Vec3::Y, back), from);
    // (cast a little further than it may find, so that what `fallen` allows at the end is met at all)
    let hit = cast(&frame, (half * 2.0 * FOOTPRINT + LIFT * 2.0).with_y(0.0), Vec3::NEG_Y * (distance + LIFT * 3.0)).filter(|hit| hit.normal.y > 0.0)?;
    let fallen = if hit.normal.y >= 1.0 - 1e-5 { start - f64::from(hit.position.y) } else { f64::from(hit.distance - LIFT) };
    (fallen >= 0.0 && fallen < f64::from(distance)).then_some(hit)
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

/// ClassicFloor looks down along seven rays of SearchDistance: under the centre, the front and the back, and the four corners of the
/// part's box at [`CLASSIC`] of its size, and a floor right where a ray starts or ends isn't found (Studio 0.751, recording
/// physics-probes/eng-phys/sensor_classic/2026-12-17-073552-1213a3, of a part 2 x 2 x 1). Which ray's floor it reports when they differ
/// is r-engine's own: the highest.
fn classic_floor(at: &Affine3A, half: Vec3, distance: f32, cast: impl Fn(Vec3, Vec3) -> Option<query::Hit>) -> Option<query::Hit> {
    let under = half_height(&at.matrix3.into(), half, Vec3::Y);
    let back = Vec3::from(at.matrix3.z_axis).with_y(0.0).normalize_or(Vec3::Z);
    let (right, from) = (Vec3::Y.cross(back), Vec3::from(at.translation) - Vec3::Y * (under * CLASSIC));
    let edge = 1e-3;
    [(0.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter()
        .filter_map(|(x, z)| cast(from + (right * (x * half.x) + back * (z * half.z)) * CLASSIC, Vec3::NEG_Y * distance))
        .filter(|hit| hit.normal.y > 0.0 && hit.distance > edge && hit.distance < distance - edge)
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
}

/// How far a part's bottom is taken to be under its centre: half its size along whichever of its axes is nearest `up`.
pub(super) fn half_height(rot: &glam::Mat3, half: Vec3, up: Vec3) -> f32 {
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

pub(super) fn install(engine: &Rc<Engine>) -> Option<Rc<Names>> {
    let names = Rc::new(Names::new(&engine.reflection)?);
    let sensor = names.sensor;
    {
        let mut behaviors = engine.behaviors.borrow_mut();
        for output in names.outputs() {
            let names = names.clone();
            behaviors.add_getter(sensor, output, getter(move |lua, engine, id| {
                on_read(engine, &names, id);
                let value = engine.state.borrow().dom.raw_get(id, output).cloned().unwrap_or(Value::Nil);
                Ok(convert::to_lua(lua, engine, &value)?)
            }));
        }
    }
    engine.state.borrow_mut().dom.count_of_class(sensor);
    // (outputs a script wrote while UpdateType was Manual are worked out anew once it is OnRead again)
    let forgets = names.clone();
    engine.hooks.borrow_mut().add_non_motion_hook(&[names.update], Box::new(move |state, id, _| {
        if state.dom.get(id).is_some_and(|object| object.class == sensor) { forgets.worked.borrow_mut().remove(&id); }
    }));
    // "Fires when one of the sensor's output properties changes value."
    let changed = names.changed;
    engine.hooks.borrow_mut().add_non_motion_hook(&names.outputs(), Box::new(move |state, id, _| {
        if state.dom.get(id).is_some_and(|object| object.class == sensor) { crate::instance::fire_event(state, id, changed, Vec::new()); }
    }));
    Some(names)
}
