//! Where the BillboardGuis in the players' GUI are on the screen, for the hit lists (ported from r-interface's input/world.rs,
//! where its pointer input meets them): the adornee's centre, moved by StudsOffsetWorldSpace and ExtentsOffsetWorldSpace in its
//! axes and by StudsOffset and ExtentsOffset in the camera's, sized by its depth before the camera, the corner on a whole device
//! pixel (as r-object draws them, measured there against 0.747 clients). Its content is laid out at the size the layout gives it
//! and [`Place::apply`] maps that space onto its rect on the screen. Unlike the pointer, GetGuiObjectsAtPosition lists the
//! objects of a BillboardGui that is not Active (measured, 0.747).

use std::rc::Rc;

use super::{Entry, Group, Ids as HitIds};
use crate::{
    ClassId, Engine, InstanceId, NameId, Reflection, State,
    gui::layout::{Layout, Transform},
    value::Value,
    world as engine_world,
};

/// The classes and names a BillboardGui's place reads
#[allow(non_snake_case)]
pub(super) struct Ids {
    BasePart: ClassId,
    Attachment: ClassId,
    Model: ClassId,
    Workspace: Option<ClassId>,
    Adornee: NameId,
    Size: NameId,
    SizeOffset: NameId,
    StudsOffset: NameId,
    StudsOffsetWorldSpace: NameId,
    ExtentsOffset: NameId,
    ExtentsOffsetWorldSpace: NameId,
    MaxDistance: NameId,
    AlwaysOnTop: NameId,
    FieldOfView: NameId,
    CFrame: NameId,
    PrimaryPart: NameId,
    PivotOffset: NameId,
    WorldPivot: NameId,
}

impl Ids {
    pub(super) fn new(reflection: &Reflection) -> Option<Ids> {
        let class = |name: &str| reflection.class_id(name);
        let name = |name: &str| reflection.name_id(name);
        Some(Ids {
            BasePart: class("BasePart")?,
            Attachment: class("Attachment")?,
            Model: class("Model")?,
            Workspace: class("Workspace"),
            Adornee: name("Adornee")?,
            Size: name("Size")?,
            SizeOffset: name("SizeOffset")?,
            StudsOffset: name("StudsOffset")?,
            StudsOffsetWorldSpace: name("StudsOffsetWorldSpace")?,
            ExtentsOffset: name("ExtentsOffset")?,
            ExtentsOffsetWorldSpace: name("ExtentsOffsetWorldSpace")?,
            MaxDistance: name("MaxDistance")?,
            AlwaysOnTop: name("AlwaysOnTop")?,
            FieldOfView: name("FieldOfView")?,
            CFrame: name("CFrame")?,
            PrimaryPart: name("PrimaryPart")?,
            PivotOffset: name("PivotOffset")?,
            WorldPivot: name("WorldPivot")?,
        })
    }
}

/// Where a BillboardGui is on the screen
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    pub root: InstanceId,
    /// Its rect on the screen, GUI pixels: left, top, width, height
    pub rect: [f64; 4],
    /// The size its content is laid out at, GUI pixels
    pub laid_out: [f64; 2],
    pub on_top: bool,
    /// Studs before the camera
    pub depth: f64,
    pub clips: bool,
}

impl Place {
    /// The transform from its layout's space to the screen's
    fn transform(&self) -> Transform {
        let [left, top, width, height] = self.rect;
        [width / self.laid_out[0], 0.0, 0.0, height / self.laid_out[1], left, top]
    }

    /// `entry`, an object of its content as the layout placed it, where it is on the screen
    pub(super) fn apply(&self, entry: &mut Entry) {
        let [sx, _, _, sy, tx, ty] = self.transform();
        let map = |r: [f64; 4]| [tx + r[0] * sx, ty + r[1] * sy, r[2] * sx, r[3] * sy];
        entry.matrix = Some(match entry.matrix {
            None => self.transform(),
            Some(m) => [sx * m[0], sy * m[1], sx * m[2], sy * m[3], sx * m[4] + tx, sy * m[5] + ty],
        });
        entry.flat = map(entry.flat);
        entry.clip = entry.clip.map(map);
        if let Some(groups) = &entry.groups {
            entry.groups = Some(Rc::new(groups.iter().map(|group| Group { rect: group.rect.map(map), culled: group.culled }).collect()));
        }
    }
}

#[derive(Clone, Copy)]
struct V3([f32; 3]);

impl V3 {
    const ZERO: V3 = V3([0.0; 3]);
    fn dot(self, o: V3) -> f32 {
        self.0[0] * o.0[0] + self.0[1] * o.0[1] + self.0[2] * o.0[2]
    }
    fn add(self, o: V3) -> V3 {
        V3([self.0[0] + o.0[0], self.0[1] + o.0[1], self.0[2] + o.0[2]])
    }
    fn sub(self, o: V3) -> V3 {
        V3([self.0[0] - o.0[0], self.0[1] - o.0[1], self.0[2] - o.0[2]])
    }
    fn mul(self, o: V3) -> V3 {
        V3([self.0[0] * o.0[0], self.0[1] * o.0[1], self.0[2] * o.0[2]])
    }
    fn scale(self, k: f32) -> V3 {
        V3([self.0[0] * k, self.0[1] * k, self.0[2] * k])
    }
    fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
    fn min(self, o: V3) -> V3 {
        V3([self.0[0].min(o.0[0]), self.0[1].min(o.0[1]), self.0[2].min(o.0[2])])
    }
    fn max(self, o: V3) -> V3 {
        V3([self.0[0].max(o.0[0]), self.0[1].max(o.0[1]), self.0[2].max(o.0[2])])
    }
}

/// A frame: its three axes (columns) and its position
#[derive(Clone, Copy)]
struct Frame {
    axes: [V3; 3],
    at: V3,
}

impl Frame {
    const IDENTITY: Frame = Frame { axes: [V3([1.0, 0.0, 0.0]), V3([0.0, 1.0, 0.0]), V3([0.0, 0.0, 1.0])], at: V3::ZERO };

    fn of(affine: glam::Affine3A) -> Frame {
        Frame {
            axes: [V3(affine.matrix3.x_axis.to_array()), V3(affine.matrix3.y_axis.to_array()), V3(affine.matrix3.z_axis.to_array())],
            at: V3(affine.translation.to_array()),
        }
    }
    fn vector(&self, v: V3) -> V3 {
        self.axes[0].scale(v.0[0]).add(self.axes[1].scale(v.0[1])).add(self.axes[2].scale(v.0[2]))
    }
    fn point(&self, v: V3) -> V3 {
        self.at.add(self.vector(v))
    }
    /// A world point in this frame's axes (they are orthonormal)
    fn local(&self, p: V3) -> V3 {
        let d = p.sub(self.at);
        V3([d.dot(self.axes[0]), d.dot(self.axes[1]), d.dot(self.axes[2])])
    }
    fn then(&self, inner: &Frame) -> Frame {
        Frame { axes: inner.axes.map(|axis| self.vector(axis)), at: self.point(inner.at) }
    }
}

fn flag(state: &State, id: InstanceId, name: NameId, default: bool) -> bool {
    match state.dom.raw_get(id, name) {
        Some(Value::Bool(on)) => *on,
        _ => default,
    }
}

fn vector(state: &State, id: InstanceId, name: NameId) -> V3 {
    match state.dom.raw_get(id, name) {
        Some(Value::Vector3(v)) => V3([v.x, v.y, v.z]),
        _ => V3::ZERO,
    }
}

fn cframe(state: &State, id: InstanceId, name: NameId) -> Option<Frame> {
    state.dom.raw_get(id, name).and_then(engine_world::cframe_of).map(Frame::of)
}

/// Where each BillboardGui among `roots` (the displayed LayerCollectors) is on the screen, bottom first: the ones drawn in the
/// world below the AlwaysOnTop ones, the farther below the nearer. None on a server or without a camera.
pub(super) fn places(engine: &Engine, state: &State, layout: &Layout, ids: &HitIds, roots: &[InstanceId]) -> Vec<Place> {
    let (Some(billboard), Some(w)) = (ids.BillboardGui, ids.world.as_ref()) else { return Vec::new() };
    if engine.options.server() {
        return Vec::new();
    }
    let Some(camera) = engine_world::camera::current(engine) else { return Vec::new() };
    let eye = Frame::of(engine_world::frame::affine_of(state.dom.raw_get(camera, engine_world::cframe_name(engine))));
    let [right, up, back] = eye.axes;
    // (the radians a client holds: `degrees * pi / 180` in float32)
    let degrees = state.dom.number(camera, w.FieldOfView).unwrap_or(70.0) as f32;
    let tan = (degrees * std::f32::consts::PI / 180.0 * 0.5).tan();
    let (width, height) = engine_world::camera::viewport_size(engine, camera);
    let near = engine_world::camera::near_plane(engine, camera);
    let scale = layout.pixel_scale.max(1e-6);
    // (the device pixels the world is drawn in, the GUI scale there in whole 1/1024 steps, and the pixels per stud at one stud of
    // depth)
    let grid = [(f64::from(width) * scale).round() as f32, (f64::from(height) * scale).round() as f32];
    let gui_scale = (scale as f32 * 1024.0).floor().max(1.0) / 1024.0;
    let focal = grid[1] * 0.5 / tan;
    let mut out = Vec::new();
    for &root in roots {
        if state.dom.at(root).class != billboard || !flag(state, root, ids.Enabled, true) {
            continue;
        }
        let Some(record) = layout.record(root).filter(|record| record.w > 0.0 && record.h > 0.0) else { continue };
        let Some((frame, half)) = anchor(engine, state, w, root) else { continue };
        let half_axes = [0, 1, 2].map(|axis| frame.axes[axis].scale(half.0[axis]));
        let reach = |axis: V3| half_axes.iter().map(|half| axis.dot(*half).abs()).sum::<f32>();
        // (StudsOffsetWorldSpace and ExtentsOffsetWorldSpace in the adornee's axes, StudsOffset and ExtentsOffset in the camera's,
        // z towards it, ExtentsOffset in the adornee's reach along each)
        let world_offset = frame.vector(vector(state, root, w.StudsOffsetWorldSpace).add(vector(state, root, w.ExtentsOffsetWorldSpace).mul(half)));
        let offset = vector(state, root, w.StudsOffset).add(vector(state, root, w.ExtentsOffset).mul(V3([reach(right), reach(up), reach(back)])));
        let position = frame.at.add(world_offset).add(right.scale(offset.0[0])).add(up.scale(offset.0[1])).add(back.scale(offset.0[2]));
        let relative = position.sub(eye.at);
        // (sized by its depth before the camera, not its distance)
        let depth = -relative.dot(back);
        if depth <= near {
            continue;
        }
        let max_distance = state.dom.number(root, w.MaxDistance).unwrap_or(0.0) as f32;
        if max_distance > 0.0 && relative.length() > max_distance {
            continue;
        }
        let [x_scale, x_offset, y_scale, y_offset] = match state.dom.raw_get(root, w.Size) {
            Some(Value::UDim2(size)) => [size.x.scale, size.x.offset as f32, size.y.scale, size.y.offset as f32],
            _ => [0.0; 4],
        };
        let pixel_width = (x_scale * focal / depth + x_offset * gui_scale).round();
        let pixel_height = (y_scale * focal / depth + y_offset * gui_scale).round();
        if pixel_width < 1.0 || pixel_height < 1.0 {
            continue;
        }
        let size_offset = match state.dom.raw_get(root, w.SizeOffset) {
            Some(Value::Vector2(v)) => [v.x, v.y],
            _ => [0.0; 2],
        };
        // (centred on the projected point, SizeOffset moving it right and up by fractions of its size, the corner on a whole
        // pixel: a half pixel rounds right and up)
        let x = relative.dot(right) / depth * focal + grid[0] * 0.5 + size_offset[0] * pixel_width;
        let y = -relative.dot(up) / depth * focal + grid[1] * 0.5 - size_offset[1] * pixel_height;
        let left = (x - pixel_width * 0.5 + 0.5).floor();
        let top = (y - pixel_height * 0.5 - 0.5).ceil();
        out.push(Place {
            root,
            rect: [left, top, pixel_width, pixel_height].map(|pixels| f64::from(pixels) / scale),
            laid_out: [record.w, record.h],
            on_top: flag(state, root, w.AlwaysOnTop, false),
            depth: f64::from(depth),
            clips: flag(state, root, ids.ClipsDescendants, false),
        });
    }
    out.sort_by(|a, b| a.on_top.cmp(&b.on_top).then(b.depth.total_cmp(&a.depth)));
    out
}

fn is(engine: &Engine, class: ClassId, of: ClassId) -> bool {
    engine.reflection.class(class).is_a(of)
}

/// The frame a BillboardGui sits on and the half size of its box (zero for an attachment): its Adornee, else its parent; a part's
/// frame, an attachment's world frame, a model's box turned as its pivot
fn anchor(engine: &Engine, state: &State, w: &Ids, root: InstanceId) -> Option<(Frame, V3)> {
    let target = match state.dom.raw_get(root, w.Adornee) {
        Some(Value::Instance(id)) => *id,
        _ => state.dom.at(root).parent?,
    };
    let class = state.dom.get(target)?.class;
    // (one adorned to an instance out of the Workspace is not drawn)
    if !state.dom.is_descendant_of(target, engine.world().workspace) {
        return None;
    }
    if is(engine, class, w.BasePart) {
        let size = vector(state, target, w.Size);
        return Some((cframe(state, target, w.CFrame).unwrap_or(Frame::IDENTITY), size.scale(0.5)));
    }
    if is(engine, class, w.Attachment) {
        return Some((Frame::of(engine_world::world_cframe(state, engine, target)), V3::ZERO));
    }
    // (the Workspace is a Model by class: not drawn)
    if is(engine, class, w.Model) && Some(class) != w.Workspace {
        return Some(model_box(engine, state, w, target));
    }
    None
}

/// A model's box (GetBoundingBox): turned as its pivot (its PrimaryPart's frame times its PivotOffset, else its WorldPivot), around
/// all its parts' corners; its centre's frame and its half size
fn model_box(engine: &Engine, state: &State, w: &Ids, model: InstanceId) -> (Frame, V3) {
    let primary = match state.dom.raw_get(model, w.PrimaryPart) {
        Some(Value::Instance(id)) if state.dom.get(*id).is_some_and(|part| is(engine, part.class, w.BasePart)) => Some(*id),
        _ => None,
    };
    let pivot = match primary.and_then(|part| cframe(state, part, w.CFrame)) {
        Some(frame) => frame.then(&cframe(state, model, w.PivotOffset).unwrap_or(Frame::IDENTITY)),
        None => cframe(state, model, w.WorldPivot).unwrap_or(Frame::IDENTITY),
    };
    let (mut low, mut high) = (V3([f32::INFINITY; 3]), V3([f32::NEG_INFINITY; 3]));
    let mut stack: Vec<InstanceId> = state.dom.at(model).children.to_vec();
    while let Some(id) = stack.pop() {
        let Some(instance) = state.dom.get(id) else { continue };
        stack.extend(instance.children.iter().copied());
        if !is(engine, instance.class, w.BasePart) {
            continue;
        }
        let part = cframe(state, id, w.CFrame).unwrap_or(Frame::IDENTITY);
        let half = vector(state, id, w.Size).scale(0.5);
        for corner in 0..8 {
            let sign = |bit: usize| if corner & (1 << bit) == 0 { -1.0 } else { 1.0 };
            let local = pivot.local(part.point(V3([sign(0) * half.0[0], sign(1) * half.0[1], sign(2) * half.0[2]])));
            low = low.min(local);
            high = high.max(local);
        }
    }
    if low.0[0] > high.0[0] {
        return (pivot, V3::ZERO);
    }
    let centre = pivot.point(low.add(high).scale(0.5));
    (Frame { axes: pivot.axes, at: centre }, high.sub(low).scale(0.5))
}

/// BillboardGui.CurrentDistance on a client, set each frame at the layout point: the distance in studs from the camera to the place
/// the billboard sits on (its anchor's centre, before StudsOffset and the other offsets), in float32; with a DistanceStep above 0 the
/// nearest multiple of it. "A changed event does not fire for this property unless DistanceStep is more than 0"
/// (create.roblox.com/docs/reference/engine/classes/BillboardGui#CurrentDistance), so only a stepped one signals. Measured in Studio
/// 0.751 (r-interface recording ui-world/surface-billboard-values, billboards in a part 20.4 studs before a scriptable camera): 0
/// right after one gets its parent; 20.4 frames later, with a StudsOffset of (2, 1, 0) too, 30.4 on an Adornee 10 studs farther, 20
/// with a DistanceStep of 1 and of 4; once the camera is 27.9 away, 27.9, and 28 with either step.
pub(crate) struct Distances {
    billboard: ClassId,
    containers: [Option<ClassId>; 3],
    current: NameId,
    step: NameId,
    fov: NameId,
    w: Ids,
}

impl Distances {
    pub(crate) fn new(reflection: &Reflection) -> Option<Distances> {
        Some(Distances {
            billboard: reflection.class_id("BillboardGui")?,
            containers: [reflection.class_id("Workspace"), reflection.class_id("PlayerGui"), reflection.class_id("CoreGui")],
            current: reflection.name_id("CurrentDistance")?,
            step: reflection.name_id("DistanceStep")?,
            fov: reflection.name_id("FieldOfView")?,
            w: Ids::new(reflection)?,
        })
    }

    /// Whether `id` is where a client draws a BillboardGui: in the Workspace or a player's GUI
    fn shown(&self, state: &State, id: InstanceId) -> bool {
        let mut at = state.dom.get(id).and_then(|held| held.parent);
        while let Some(node) = at {
            let Some(held) = state.dom.get(node) else { return false };
            if self.containers.contains(&Some(held.class)) {
                return true;
            }
            at = held.parent;
        }
        false
    }

    pub(crate) fn update(&self, engine: &Engine) {
        if engine.options.server() {
            return;
        }
        let Some(camera) = engine_world::camera::current(engine) else { return };
        // (a BillboardGui sized in studs is that many studs at its anchor's depth before the camera, in GUI pixels: the view's
        // height over 2 tan(FieldOfView / 2) times the depth; the layout rounds it to device pixels, Layout::set_billboard_scale)
        let (_, view_height) = engine_world::camera::viewport_size(engine, camera);
        let mut scales = Vec::new();
        let writes = {
            let mut state = engine.state.borrow_mut();
            let billboards = state.dom.instances_of_class(self.billboard);
            if billboards.is_empty() {
                return;
            }
            let view = Frame::of(engine_world::frame::affine_of(state.dom.raw_get(camera, engine_world::cframe_name(engine))));
            let eye = view.at;
            let look = view.axes[2].scale(-1.0);
            let half_fov = (state.dom.number(camera, self.fov).unwrap_or(70.0) / 2.0).to_radians();
            let mut writes = Vec::with_capacity(billboards.len());
            for id in billboards {
                if !self.shown(&state, id) {
                    continue;
                }
                let Some((frame, _)) = anchor(engine, &state, &self.w, id) else { continue };
                let distance = frame.at.sub(eye).length();
                let depth = f64::from(frame.at.sub(eye).dot(look));
                scales.push((id, (depth > 0.0).then(|| f64::from(view_height) / (2.0 * half_fov.tan() * depth))));
                let step = state.dom.number(id, self.step).unwrap_or(0.0) as f32;
                let stepped = step > 0.0;
                let value = if stepped { (distance / step).round() * step } else { distance };
                writes.push((id, f64::from(value), stepped));
            }
            writes
        };
        {
            let hooks = engine.hooks.borrow();
            let mut state = engine.state.borrow_mut();
            for (id, value, stepped) in writes {
                if stepped {
                    crate::instance::raw_set(&mut state, &engine.reflection, &hooks, id, self.current, Value::Number(value));
                } else {
                    crate::instance::raw_set_unsignalled(&mut state, &engine.reflection, &hooks, id, self.current, Value::Number(value));
                }
            }
        }
        if let Ok(mut guard) = engine.layout().try_borrow_mut() && let Some(layout) = guard.as_mut() {
            let state = engine.state.borrow();
            for (id, scale) in scales {
                layout.set_billboard_scale(&state, id, scale);
            }
        }
    }
}
