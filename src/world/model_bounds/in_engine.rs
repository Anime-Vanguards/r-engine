//! What the crate `engine` has of `world::model_bounds`, which itself is in `world`: a model's box and the pivot of a model that has
//! none of its own, which Model:GetPivot and what hangs from the model (world/in_engine.rs `model_pivot`) both take

use lune_roblox::datatypes::types::float32::{self as f32m, Rot, Vec3};
use crate::luau::prelude::*;
use rbx_dom_weak::types::{self as dom, Variant};

use crate::value::Value;

/// A CFrame as the scripts' arithmetic takes it: its position and its rotation by rows
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Frame {
    position: Vec3,
    rotation: Rot,
}

impl Frame {
    #[doc(hidden)]
    pub const IDENTITY: Frame = Frame { position: [0.0; 3], rotation: f32m::IDENTITY };

    #[doc(hidden)]
    pub fn of(value: Option<&Value>) -> Option<Frame> {
        let Some(Value::Dom(variant)) = value else { return None };
        let Variant::CFrame(v) = &**variant else { return None };
        let row = |r: &dom::Vector3| [r.x, r.y, r.z];
        let o = &v.orientation;
        Some(Frame { position: row(&v.position), rotation: [row(&o.x), row(&o.y), row(&o.z)] })
    }

    #[doc(hidden)]
    pub fn to_lua(self, lua: &Lua) -> LuaResult<LuaValue> {
        let row = |r: Vec3| dom::Vector3::new(r[0], r[1], r[2]);
        let [x, y, z] = self.rotation;
        let frame = dom::CFrame::new(row(self.position), dom::Matrix3::new(row(x), row(y), row(z)));
        crate::lua::convert::dom_to_lua(lua, &Variant::CFrame(frame))
    }

    /// The same frame as the engine's own arithmetic takes it
    #[doc(hidden)]
    pub fn to_affine(self) -> glam::Affine3A {
        let row = |r: Vec3| dom::Vector3::new(r[0], r[1], r[2]);
        let [x, y, z] = self.rotation;
        super::frame::to_affine(&dom::CFrame::new(row(self.position), dom::Matrix3::new(row(x), row(y), row(z))))
    }

    #[doc(hidden)]
    pub fn is_number(&self) -> bool {
        !self.position.iter().chain(self.rotation.iter().flatten()).any(|value| value.is_nan())
    }

    /// `self * other` (lune_roblox cframe.rs)
    #[doc(hidden)]
    pub fn times(&self, other: &Frame) -> Frame {
        Frame { position: self.point(other.position), rotation: f32m::mat_mul(&self.rotation, &other.rotation) }
    }

    /// `self * point`
    #[doc(hidden)]
    pub fn point(&self, v: Vec3) -> Vec3 {
        let (p, rv) = (self.position, f32m::mat_vec(&self.rotation, v));
        [rv[0] + p[0], rv[1] + p[1], rv[2] + p[2]]
    }

    /// `self:Inverse()`
    #[doc(hidden)]
    pub fn inverse(&self) -> Frame {
        let (p, t) = (self.position, f32m::transpose(&self.rotation));
        let position = [0, 1, 2].map(|i| 0.0 - ((t[i][0] * p[0] + t[i][1] * p[1]) + t[i][2] * p[2]));
        Frame { position, rotation: t }
    }
}

/// A part as its model's box takes it
#[doc(hidden)]
pub struct Part {
    #[doc(hidden)]
    pub frame: Frame,
    #[doc(hidden)]
    pub size: Vec3,
}

/// services.luau `PartBounds`: the box of `parts` along `basis`'s axes, its centre's frame and its size; None of no part
#[doc(hidden)]
pub fn bounds(parts: &[Part], basis: &Frame) -> Option<(Frame, Vec3)> {
    let into = basis.inverse();
    let mut reach: Option<(Vec3, Vec3)> = None;
    for part in parts {
        let transform = into.times(&part.frame);
        let half = part.size.map(|side| side / 2.0);
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                for z in [-1.0, 1.0] {
                    let point = transform.point([half[0] * x, half[1] * y, half[2] * z]);
                    match &mut reach {
                        None => reach = Some((point, point)),
                        // (Vector3:Min and Max: the argument's component where it is less or greater, else the one held, so a first
                        // corner that is not a number stays)
                        Some((min, max)) => {
                            for axis in 0..3 {
                                if point[axis] < min[axis] {
                                    min[axis] = point[axis];
                                }
                                if point[axis] > max[axis] {
                                    max[axis] = point[axis];
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let (min, max) = reach?;
    let centre = Frame { position: [0, 1, 2].map(|i| (min[i] + max[i]) / 2.0), rotation: f32m::IDENTITY };
    Some((basis.times(&centre), [0, 1, 2].map(|i| max[i] - min[i])))
}

/// services.luau `R.PivotBasis`: the frame of the part covering the most ground, the first of equals (in doubles, as Luau's numbers)
#[doc(hidden)]
pub fn basis(parts: &[Part]) -> Option<Frame> {
    let (mut best, mut most) = (None, -1.0f64);
    for Part { frame, size } in parts {
        let along = |row: Vec3| {
            let side = |i: usize| f64::from(row[i]).abs() * f64::from(size[i]);
            side(0) + side(1) + side(2)
        };
        let ground = along(frame.rotation[0]) * along(frame.rotation[2]);
        if ground > most {
            (best, most) = (Some(*frame), ground);
        }
    }
    best
}

/// The pivot of a model that has none of its own: its box's centre, the box taken along its widest part's axes
#[doc(hidden)]
pub fn loose_pivot(parts: &[Part]) -> Frame {
    bounds(parts, &basis(parts).unwrap_or(Frame::IDENTITY)).map_or(Frame::IDENTITY, |(centre, _)| centre)
}
