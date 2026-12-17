//! ControllerPartSensor (https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor): "outputs data about another
//! BasePart based on Humanoid floor and ladder detection logic". A script that reads an output, and a ControllerManager before each
//! step, work it out from where the parts are then ([`refresh`]); with UpdateType Manual "the output properties will never change.
//! Instead, you can write your own scripts to set the output properties as you like".
//!
//! A floor sensor casts down the world from its parent part and the corners of its footprint, at most SearchDistance, and takes the
//! highest place it meets. A ladder sensor casts along its parent's forward vector at heights from LadderSearchOffset below the part
//! to LadderSearchHeight above that, and senses a TrussPart, or rungs: places it meets with an opening between them no taller than
//! [`OPENING`] allows. The reference gives neither the rays nor the spacing.
use std::{cell::RefCell, rc::Rc};
use glam::{Affine3A, Vec3};
use crate::{Engine, InstanceId, NameId, Value, lua::convert, reflection::EnumItemId, services::getter};
use super::{frame, joints, query, world_cframe, world_root_of};

/// The rays of a floor sensor, as shares of the part's half width and depth: its centre, then towards each corner and edge.
const FOOTPRINT: [(f32, f32); 9] = [(0.0, 0.0), (0.8, 0.8), (0.8, -0.8), (-0.8, 0.8), (-0.8, -0.8), (0.8, 0.0), (-0.8, 0.0), (0.0, 0.8), (0.0, -0.8)];
/// How many heights a ladder sensor looks at.
const RUNG_RAYS: usize = 33;
/// The tallest opening between two rungs, as a share of LadderSearchOffset, which "scales the rung-spacing tolerance": two studs at
/// its default of 5.
const OPENING: f32 = 0.4;

#[derive(Clone, Copy)]
pub(crate) struct Sensed {
    pub part: InstanceId,
    pub point: Vec3,
    pub normal: Vec3,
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
    height: NameId,
    offset: NameId,
    mode: NameId,
    update: NameId,
    changed: NameId,
    manual: EnumItemId,
    ladder: [Option<EnumItemId>; 2],
    air: EnumItemId,
    part: crate::ClassId,
    truss: Option<crate::ClassId>,
    world: crate::ClassId,
    sensor: crate::ClassId,
    filter: RefCell<query::Filter>,
}

impl Names {
    fn new(r: &crate::Reflection) -> Option<Self> {
        let name = |text| r.name_id(text);
        Some(Self { sensed_part: name("SensedPart")?, hit_frame: name("HitFrame")?, hit_normal: name("HitNormal")?, sensed_material: name("SensedMaterial")?,
            material: name("Material")?, group: name("CollisionGroup")?, size: name("Size")?, distance: name("SearchDistance")?,
            height: name("LadderSearchHeight")?, offset: name("LadderSearchOffset")?, mode: name("SensorMode")?, update: name("UpdateType")?,
            changed: name("OnSensorOutputChanged")?, manual: r.enum_item("SensorUpdateType", "Manual")?,
            ladder: ["Ladder", "ClassicLadder"].map(|item| r.enum_item("SensorMode", item)), air: r.enum_item("Material", "Air")?,
            part: r.class_id("BasePart")?, truss: r.class_id("TrussPart"), world: r.class_id("WorldRoot")?, sensor: r.class_id("ControllerPartSensor")?,
            filter: RefCell::default() })
    }

    pub fn class(&self) -> crate::ClassId { self.sensor }

    fn outputs(&self) -> [NameId; 4] { [self.sensed_part, self.hit_frame, self.hit_normal, self.sensed_material] }
}

/// What the sensor's outputs say, worked out first unless its UpdateType is Manual.
pub(crate) fn refresh(engine: &Engine, names: &Names, sensor: InstanceId) -> Option<Sensed> {
    let manual = engine.state.borrow().dom.raw_get(sensor, names.update).and_then(Value::as_enum) == Some(names.manual);
    if !manual { store(engine, names, sensor, sense(engine, names, sensor)); }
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
        frame::vector_value(sensed.map_or(Vec3::ZERO, |hit| hit.normal)), Value::EnumItem(material)];
    let hooks = engine.hooks.borrow();
    for (name, value) in names.outputs().into_iter().zip(values) {
        crate::instance::raw_set(&mut state, &engine.reflection, &hooks, sensor, name, value);
    }
}

fn sense(engine: &Engine, names: &Names, sensor: InstanceId) -> Option<Sensed> {
    let r = &engine.reflection;
    let mut filter = names.filter.borrow_mut();
    let (world, at, half, distance, ladder, group) = {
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
        let ladder = (mode.is_some() && names.ladder.contains(&mode)).then(|| (number(names.offset), number(names.height)));
        let group = match state.dom.raw_get(part, names.group) {
            Some(Value::String(group)) => group.clone(),
            _ => "Default".into(),
        };
        (world, world_cframe(state, engine, part), half, number(names.distance), ladder, group)
    };
    filter.collide_as(engine, world, group.as_bytes());
    let cast = |origin: Vec3, direction: Vec3| query::probe_ray(engine, world, &filter, origin, direction);
    match ladder {
        None => floor(&at, half, distance, cast),
        Some((offset, height)) => rungs(&at, distance, offset, height, cast, |part| {
            names.truss.is_some() && names.truss == engine.state.borrow().dom.get(part).map(|part| part.class)
        }),
    }.map(|hit| Sensed { part: hit.part, point: hit.position, normal: hit.normal })
}

/// The highest place under the part: "It currently always senses along the negative up vector of the world."
fn floor(at: &Affine3A, half: Vec3, distance: f32, cast: impl Fn(Vec3, Vec3) -> Option<query::Hit>) -> Option<query::Hit> {
    let centre = Vec3::from(at.translation);
    let back = Vec3::from(at.matrix3.z_axis).with_y(0.0).normalize_or(Vec3::Z);
    let right = Vec3::Y.cross(back);
    FOOTPRINT.iter().filter_map(|&(x, z)| cast(centre + right * (half.x * x) + back * (half.z * z), Vec3::NEG_Y * distance))
        .filter(|hit| hit.normal.y > 0.0)
        .reduce(|best, hit| if hit.position.y > best.position.y + 1e-4 { hit } else { best })
}

/// "It currently always senses along the forward vector of its parent BasePart", in the height range from `offset` under the part
/// to `height` over that. The place nearest the part's own height is the hit.
fn rungs(at: &Affine3A, distance: f32, offset: f32, height: f32, cast: impl Fn(Vec3, Vec3) -> Option<query::Hit>, truss: impl Fn(InstanceId) -> bool) -> Option<query::Hit> {
    let forward = (-Vec3::from(at.matrix3.z_axis)).with_y(0.0).try_normalize()?;
    let centre = Vec3::from(at.translation);
    let spacing = height / (RUNG_RAYS - 1) as f32;
    let mut last: Option<(usize, query::Hit)> = None;
    let mut near: Option<query::Hit> = None;
    let mut climbable = false;
    for ray in 0..RUNG_RAYS {
        let Some(hit) = cast(centre + Vec3::Y * (ray as f32 * spacing - offset), forward * distance) else { continue };
        if hit.normal.y.abs() > 0.5 { continue; }
        climbable |= truss(hit.part);
        if let Some((from, below)) = last {
            let gap = (ray - from - 1) as f32 * spacing;
            climbable |= gap > 0.0 && gap <= offset * OPENING && below.normal.dot(hit.normal) > 0.99;
        }
        if near.is_none_or(|best| (hit.position.y - centre.y).abs() < (best.position.y - centre.y).abs()) { near = Some(hit); }
        last = Some((ray, hit));
    }
    near.filter(|_| climbable)
}

pub(super) fn install(engine: &Rc<Engine>) -> Option<Rc<Names>> {
    let names = Rc::new(Names::new(&engine.reflection)?);
    let sensor = names.sensor;
    {
        let mut behaviors = engine.behaviors.borrow_mut();
        for output in names.outputs() {
            let names = names.clone();
            behaviors.add_getter(sensor, output, getter(move |lua, engine, id| {
                refresh(engine, &names, id);
                let value = engine.state.borrow().dom.raw_get(id, output).cloned().unwrap_or(Value::Nil);
                Ok(convert::to_lua(lua, engine, &value)?)
            }));
        }
    }
    // "Fires when one of the sensor's output properties changes value."
    let changed = names.changed;
    engine.hooks.borrow_mut().add_non_motion_hook(&names.outputs(), Box::new(move |state, id, _| {
        if state.dom.get(id).is_some_and(|object| object.class == sensor) { crate::instance::fire_event(state, id, changed, Vec::new()); }
    }));
    Some(names)
}
