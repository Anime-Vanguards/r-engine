use core::fmt;
use std::ops;

use crate::bindings::*;
use glam::{Vec2, Vec3};
use rbx_dom_weak::types::Vector2 as DomVector2;

use crate::exports::TableBuilder;

use crate::exports::LuaExportsTable;

use super::{super::*, charge_host_nanos, datatype_price as price};
use crate::datatypes::script_error::{
    incompatible, invalid_method_arg, luau_arg_named, luau_number, luau_self, reflected_arg, reflected_float_arg,
    same_operands, script_error, userdata_of,
};

/**
    An implementation of the [Vector2](https://create.roblox.com/docs/reference/engine/datatypes/Vector2)
    Roblox datatype, backed by [`glam::Vec2`].

    This implements all documented properties, methods &
    constructors of the Vector2 class as of October 2025.
*/
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vector2(pub Vec2);

impl LuaExportsTable for Vector2 {
    const EXPORT_NAME: &'static str = "Vector2";

    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable> {
        let vector2_new: Call = |lua, args| {
            let x: Option<f32> = args.read(lua, 1)?;
            let y: Option<f32> = args.read(lua, 2)?;

            charge_host_nanos(lua, price::VECTOR2_NEW);
            (Vector2(Vec2 { x: x.unwrap_or_default(), y: y.unwrap_or_default() })).results(lua)
        };

        TableBuilder::new(lua)?
            .with_value("xAxis", Vector2(Vec2::X))?
            .with_value("yAxis", Vector2(Vec2::Y))?
            .with_value("zero", Vector2(Vec2::ZERO))?
            .with_value("one", Vector2(Vec2::ONE))?
            .with_function("new", vector2_new)?
            .build_readonly()
    }
}

/// Each axis's sign: -1, 0 or 1 (the reference's Vector2:Sign; f32::signum gives 1 for 0)
fn vec2_sign(v: Vec2) -> Vec2 {
    let sign = |axis: f32| if axis == 0.0 { 0.0 } else { axis.signum() };
    Vec2::new(sign(v.x), sign(v.y))
}

impl Members for Vector2 {
    const MEMBERS: &'static [Member] = &[
        primitive!(Vector2, &["Magnitude", "magnitude"], price::VECTOR2_MAGNITUDE, |v: &Vector2| Primitive::Number(
            v.0.length()
        )),
        primitive!(Vector2, &["X", "x"], 0, |v: &Vector2| Primitive::Number(v.0.x)),
        primitive!(Vector2, &["Y", "y"], 0, |v: &Vector2| Primitive::Number(v.0.y)),
        Member::get(&["Unit", "unit"], |lua, args| unit(lua, &args.receiver::<Vector2>()?)?.results(lua)),
        // Methods, with a playing client's argument errors (Studio 0.747, r-engine's tools/parity/probes/datatype_errors.luau).
        // Abs, Ceil, Floor, Sign, Angle, FuzzyEq, Max and Min are checked as the client's Luau checks them, from the calling
        // line (self named as a `.` call names it, a later argument as a `:` call does); Cross, Dot and Lerp go through its
        // reflection ("Argument 2 missing or nil", "Unable to cast double to Vector2"), each in the order it checks.
        Member::method(&["Abs", "Ceil", "Floor", "Sign"], |lua, args| {
            let v = luau_self::<Vector2>(&args, args.name, "Vector2")?.0;
            (Vector2(match args.name {
                "Abs" => v.abs(),
                "Ceil" => v.ceil(),
                "Floor" => v.floor(),
                _ => vec2_sign(v),
            }))
            .results(lua)
        }),
        // atan2f(a x b, a . b) in floats, signed only when asked (Studio 0.744, tools/parity/probes/cframe_order.luau
        // measures the signed form; the unsigned one is its absolute value, as Roblox documents); fewer than two arguments
        // is the client's count error, without a position
        Member::method(&["Angle"], |lua, args| {
            finish(
                lua,
                (|| {
                    if args.len() < 2 {
                        return Err(script_error(
                            format!("Invalid number of arguments: {}, Vector2.Angle expects 2 or 3.", args.len()),
                            false,
                        ));
                    }
                    let this = luau_self::<Vector2>(&args, "Angle", "Vector2")?;
                    let rhs = luau_arg_named::<Vector2>(&args, 2, "Angle", "Vector2")?;
                    let signed = match args.get(2) {
                        None => false,
                        Some(LuaValue::Boolean(signed)) => *signed,
                        Some(other) => return Err(invalid_method_arg(&args, 3, "Angle", "boolean", other)),
                    };
                    let (a, b) = (this.0, rhs.0);
                    let angle = super::atan2::atan2(a.x * b.y - a.y * b.x, a.x * b.x + a.y * b.y);
                    Ok(if signed { angle } else { angle.abs() })
                })(),
            )
        }),
        Member::method(&["Cross"], |lua, args| {
            let rhs = reflected_arg::<Vector2>(&args, 2, "Vector2")?;
            let this = reflected_arg::<Vector2>(&args, 1, "Vector2")?;
            let this_v3 = Vec3::new(this.0.x, this.0.y, 0f32);
            let rhs_v3 = Vec3::new(rhs.0.x, rhs.0.y, 0f32);
            (this_v3.cross(rhs_v3).z).results(lua)
        }),
        Member::method(&["Dot"], |lua, args| {
            let this = reflected_arg::<Vector2>(&args, 1, "Vector2")?;
            let rhs = reflected_arg::<Vector2>(&args, 2, "Vector2")?;
            (this.0.dot(rhs.0)).results(lua)
        }),
        // (an eps over 0.1 in size is the client's message, without a position; no eps is 1e-5)
        Member::method(&["FuzzyEq"], |lua, args| {
            finish(
                lua,
                (|| {
                    if args.len() < 2 {
                        return Err(script_error(
                            format!("Invalid number of arguments: {}, Vector2.FuzzyEq expects 2 or 3.", args.len()),
                            false,
                        ));
                    }
                    let this = luau_self::<Vector2>(&args, "FuzzyEq", "Vector2")?;
                    let rhs = luau_arg_named::<Vector2>(&args, 2, "FuzzyEq", "Vector2")?;
                    let epsilon = match args.get(2) {
                        None => 1e-5f32,
                        Some(value) => luau_number(lua, value)
                            .ok_or_else(|| invalid_method_arg(&args, 3, "FuzzyEq", "number", value))?
                            as f32,
                    };
                    if epsilon.abs() > 0.1 {
                        return Err(script_error(
                            "The eps value provided to FuzzyEq should be a small positive value <= 0.1",
                            false,
                        ));
                    }
                    // (each component within eps times one more than the size of self's, as CFrame:FuzzyEq's position is: Studio 0.751,
                    // r-engine's docs_vector2 probe `fuzzy-past-epsilon` and `fuzzy-one-component`; eps alone once that is infinite)
                    let near = |a: f32, b: f32| {
                        let scale = a.abs() + 1.0;
                        (b - a).abs() <= if scale.is_infinite() { epsilon } else { epsilon * scale }
                    };
                    Ok(near(this.0.x, rhs.0.x) && near(this.0.y, rhs.0.y))
                })(),
            )
        }),
        // (and Roblox's deprecated lowercase name, measured in a client: r-engine's tools/parity/probes/camelcase.luau)
        // a + (b - a) * t in floats (Studio 0.744, tools/parity/probes/cframe_order.luau); the reflection checks self, then
        // the alpha, then the goal
        Member::method(&["Lerp", "lerp"], |lua, args| {
            let this = reflected_arg::<Vector2>(&args, 1, "Vector2")?;
            let alpha = reflected_float_arg(lua, &args, 3)? as f32;
            let rhs = reflected_arg::<Vector2>(&args, 2, "Vector2")?;
            charge_host_nanos(lua, price::VECTOR2_LERP);
            let lerp = super::float32::lerp;
            (Vector2(Vec2::new(lerp(this.0.x, rhs.0.x, alpha), lerp(this.0.y, rhs.0.y, alpha)))).results(lua)
        }),
        // Max and Min take any number of Vector2s after self (none: self)
        Member::method(&["Max", "Min"], |lua, args| {
            let name = args.name;
            let mut result = luau_self::<Vector2>(&args, name, "Vector2")?.0;
            for index in 2..=args.len() {
                let v = luau_arg_named::<Vector2>(&args, index, name, "Vector2")?.0;
                result = if name == "Max" { result.max(v) } else { result.min(v) };
            }
            (Vector2(result)).results(lua)
        }),
        // Metamethods
        Member::meta(&["__eq"], |lua, args| {
            let value: LuaValue = args.read(lua, 2)?;
            let this = &args.receiver::<Vector2>()?;
            finish(lua, {
                charge_host_nanos(lua, price::EQ);
                userdata_impl_eq(lua, this, value)
            })
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<Vector2>()?, ())?.results(lua)
        }),
        Member::meta(&["__unm"], |lua, args| {
            let this = &args.receiver::<Vector2>()?;
            finish(lua, {
                charge_host_nanos(lua, price::ARITHMETIC);
                userdata_impl_unm(lua, this, ())
            })
        }),
        // + and - take two Vector2s, whichever side the Vector2 that runs them is on: a client's Luau checks raise the
        // first that is not one, from the calling line ("invalid argument #2 (Vector2 expected, got number)")
        Member::meta(&["__add"], |lua, args| {
            let lhs: LuaValue = args.read(lua, 1)?;
            let rhs: LuaValue = args.read(lua, 2)?;

            let (a, b) = same_operands::<Vector2>(lua, &lhs, &rhs, "Vector2")?;
            charge_host_nanos(lua, price::ARITHMETIC);
            (a + b).results(lua)
        }),
        Member::meta(&["__sub"], |lua, args| {
            let lhs: LuaValue = args.read(lua, 1)?;
            let rhs: LuaValue = args.read(lua, 2)?;

            let (a, b) = same_operands::<Vector2>(lua, &lhs, &rhs, "Vector2")?;
            charge_host_nanos(lua, price::ARITHMETIC);
            (a - b).results(lua)
        }),
        // *, / and // take a Vector2 and a Vector2 or a number (a string Luau reads as one included), the number on either
        // side (measured in Studio: 2 * v, 2 / v and 2 // v per component); anything else is the client's own message
        Member::meta(&["__mul"], |lua, args| {
            let lhs: LuaValue = args.read(lua, 1)?;
            let rhs: LuaValue = args.read(lua, 2)?;

            let (a, b) = scaled(lua, &lhs, &rhs, "multiply")?;
            charge_host_nanos(lua, price::ARITHMETIC);
            (Vector2(a * b)).results(lua)
        }),
        Member::meta(&["__div"], |lua, args| {
            let lhs: LuaValue = args.read(lua, 1)?;
            let rhs: LuaValue = args.read(lua, 2)?;

            let (a, b) = scaled(lua, &lhs, &rhs, "divide")?;
            charge_host_nanos(lua, price::ARITHMETIC);
            (Vector2(a / b)).results(lua)
        }),
        Member::meta(&["__idiv"], |lua, args| {
            let lhs: LuaValue = args.read(lua, 1)?;
            let rhs: LuaValue = args.read(lua, 2)?;

            let (a, b) = scaled(lua, &lhs, &rhs, "floor divide")?;
            charge_host_nanos(lua, price::ARITHMETIC);
            (Vector2((a / b).floor())).results(lua)
        }),
    ];
}

/// The operands of a *, / or // as vectors (a number splatted), in their order.
fn scaled(lua: &Lua, lhs: &LuaValue, rhs: &LuaValue, verb: &str) -> LuaResult<(Vec2, Vec2)> {
    let side = |value: &LuaValue| match userdata_of::<Vector2>(Some(value)) {
        Some(v) => Some((v.0, true)),
        None => luau_number(lua, value).map(|n| (Vec2::splat(n as f32), false)),
    };
    match (side(lhs), side(rhs)) {
        (Some((a, a_vector)), Some((b, b_vector))) if a_vector || b_vector => Ok((a, b)),
        _ => Err(incompatible(verb, "Vector2")),
    }
}

fn unit(lua: &Lua, this: &Vector2) -> LuaResult<Vector2> {
    charge_host_nanos(lua, price::MEMBER_NEW);
    Ok(Vector2(this.0.normalize()))
}

impl fmt::Display for Vector2 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // 9 significant digits ("0.333333343, -2.5"; Studio 0.744)
        write!(f, "{}, {}", super::format_g(f64::from(self.0.x), 9), super::format_g(f64::from(self.0.y), 9))
    }
}

impl ops::Neg for Vector2 {
    type Output = Self;
    fn neg(self) -> Self::Output {
        Vector2(-self.0)
    }
}

impl ops::Add for Vector2 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Vector2(self.0 + rhs.0)
    }
}

impl ops::Sub for Vector2 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Vector2(self.0 - rhs.0)
    }
}

impl ops::Mul for Vector2 {
    type Output = Vector2;
    fn mul(self, rhs: Self) -> Self::Output {
        Self(self.0 * rhs.0)
    }
}

impl ops::Mul<f32> for Vector2 {
    type Output = Vector2;
    fn mul(self, rhs: f32) -> Self::Output {
        Self(self.0 * rhs)
    }
}

impl ops::Div for Vector2 {
    type Output = Vector2;
    fn div(self, rhs: Self) -> Self::Output {
        Self(self.0 / rhs.0)
    }
}

impl ops::Div<f32> for Vector2 {
    type Output = Vector2;
    fn div(self, rhs: f32) -> Self::Output {
        Self(self.0 / rhs)
    }
}

impl IDiv for Vector2 {
    type Output = Vector2;
    fn idiv(self, rhs: Self) -> Self::Output {
        Self((self.0 / rhs.0).floor())
    }
}

impl IDiv<f32> for Vector2 {
    type Output = Vector2;
    fn idiv(self, rhs: f32) -> Self::Output {
        Self((self.0 / rhs).floor())
    }
}

impl From<DomVector2> for Vector2 {
    fn from(v: DomVector2) -> Self {
        Vector2(Vec2 { x: v.x, y: v.y })
    }
}

impl From<Vector2> for DomVector2 {
    fn from(v: Vector2) -> Self {
        DomVector2 { x: v.0.x, y: v.0.y }
    }
}
