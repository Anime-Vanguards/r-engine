use core::fmt;

use crate::bindings::*;
use glam::{Mat4, Vec3};
use rbx_dom_weak::types::Region3 as DomRegion3;

use crate::exports::TableBuilder;

use crate::exports::LuaExportsTable;

use super::{super::*, CFrame, Vector3, cframe::optional_vector_arg, native_vector};
use crate::datatypes::script_error::{reflected_arg, reflected_float_arg};

/**
    An implementation of the [Region3](https://create.roblox.com/docs/reference/engine/datatypes/Region3)
    Roblox datatype, backed by [`glam::Vec3`].

    This implements all documented properties, methods & constructors of the Region3 class as of October 2025.
*/
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region3 {
    pub(crate) min: Vec3,
    pub(crate) max: Vec3,
}

impl LuaExportsTable for Region3 {
    const EXPORT_NAME: &'static str = "Region3";

    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable> {
        // (two Vector3s checked as a client's Luau checks them, naming the constructor; one not passed is the zero vector:
        // Studio 0.747, r-engine's tools/parity/probes/datatype_errors.luau)
        let region3_new: Call = |lua, args| {
            let min = optional_vector_arg(lua, &args, 1, "new")?.unwrap_or(Vec3::ZERO);
            let max = optional_vector_arg(lua, &args, 2, "new")?.unwrap_or(Vec3::ZERO);
            (Region3 { min, max }).results(lua)
        };

        TableBuilder::new(lua)?.with_function("new", region3_new)?.build_readonly()
    }
}

impl Members for Region3 {
    const MEMBERS: &'static [Member] = &[
        Member::get(&["CFrame"], |lua, args| {
            let this = &args.receiver::<Region3>()?;

            (CFrame(Mat4::from_translation(this.min.lerp(this.max, 0.5)))).results(lua)
        }),
        Member::get(&["Size"], |lua, args| {
            let this = &args.receiver::<Region3>()?;
            (native_vector(this.max - this.min)).results(lua)
        }),
        // Methods
        // (a playing client's reflection checks the resolution, then self: "Argument 2 missing or nil", "Unable to cast
        // string to float", "Unable to cast double to Region3"; Studio 0.747, r-engine's tools/parity/probes/datatype_errors.luau)
        Member::method(&["ExpandToGrid"], |lua, args| {
            let resolution = reflected_float_arg(lua, &args, 2)? as f32;
            let this = reflected_arg::<Region3>(&args, 1, "Region3")?;
            (Region3 {
                min: (this.min / resolution).floor() * resolution,
                max: (this.max / resolution).ceil() * resolution,
            })
            .results(lua)
        }),
        // Metamethods
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<Region3>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<Region3>()?, ())?.results(lua)
        }),
    ];
}

impl fmt::Display for Region3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // its CFrame (the centre, (min + max) * 0.5 in floats, no rotation) and its Size (max - min), 9 significant
        // digits each: "0.333333313, -0.125, 0.0500000007, 1, 0, 0, 0, 1, 0, 0, 0, 1; 1.33333337, 4.75, 0.100000001" for
        // Region3.new((-1/3, -2.5, 0), (1, 2.25, 0.1)) (Studio 0.744)
        let g = |value: f32| super::format_g(f64::from(value), 9);
        let (center, size) = ((self.min + self.max) * 0.5, self.max - self.min);
        write!(
            f,
            "{}, {}, {}, 1, 0, 0, 0, 1, 0, 0, 0, 1; {}, {}, {}",
            g(center.x),
            g(center.y),
            g(center.z),
            g(size.x),
            g(size.y),
            g(size.z)
        )
    }
}

impl Region3 {
    /// The region's corners as a remote carries them: a client holds a region as its centre and size and sends the
    /// corners centre -/+ half the size, in float32, which the receiver makes its region of (Region3.new(Vector3.new(-1, 0,
    /// 0), Vector3.new(1.1, 1, 1)) arrives centred at x 0.049999982, not 0.050000012, and unequal to the one made there:
    /// Roblox 0.747, r-engine's tools/parity/probes/loopback/remote_datatypes.luau). `From<Region3> for DomRegion3`
    /// rounds each fractional part to 1/65536 instead (for files).
    pub fn sent(&self) -> DomRegion3 {
        let (center, half) = ((self.min + self.max) * 0.5, (self.max - self.min) * 0.5);
        let vector = |v: Vec3| rbx_dom_weak::types::Vector3::new(v.x, v.y, v.z);
        DomRegion3::new(vector(center - half), vector(center + half))
    }
}

impl From<DomRegion3> for Region3 {
    fn from(v: DomRegion3) -> Self {
        Region3 { min: Vector3::from(v.min).0, max: Vector3::from(v.max).0 }
    }
}

impl From<Region3> for DomRegion3 {
    fn from(v: Region3) -> Self {
        DomRegion3 { min: Vector3(v.min).into(), max: Vector3(v.max).into() }
    }
}
