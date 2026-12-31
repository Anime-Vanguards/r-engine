use core::fmt;

use crate::bindings::*;
use rbx_dom_weak::types::Axes as DomAxes;

use crate::exports::TableBuilder;

use crate::exports::LuaExportsTable;

use super::{super::*, EnumItem};

/**
    An implementation of the [Axes](https://create.roblox.com/docs/reference/engine/datatypes/Axes) Roblox datatype.

    This implements all documented properties, methods & constructors of the Axes class as of October 2025.
*/
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axes {
    pub(crate) x: bool,
    pub(crate) y: bool,
    pub(crate) z: bool,
}

impl LuaExportsTable for Axes {
    const EXPORT_NAME: &'static str = "Axes";

    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable> {
        let axes_new: Call = |lua, args| {
            finish(
                lua,
                (|| {
                    let mut x = false;
                    let mut y = false;
                    let mut z = false;

                    let mut check = |e: &EnumItem| {
                        if e.parent.desc.name == "Axis" {
                            match &e.name {
                                name if name == "X" => x = true,
                                name if name == "Y" => y = true,
                                name if name == "Z" => z = true,
                                _ => {}
                            }
                        } else if e.parent.desc.name == "NormalId" {
                            match &e.name {
                                name if name == "Left" || name == "Right" => x = true,
                                name if name == "Top" || name == "Bottom" => y = true,
                                name if name == "Front" || name == "Back" => z = true,
                                _ => {}
                            }
                        }
                    };

                    for (index, arg) in args.iter().enumerate() {
                        if let LuaValue::UserData(u) = arg {
                            if let Ok(e) = u.snapshot::<EnumItem>() {
                                check(&e);
                            } else {
                                return Err(LuaError::Message(format!(
                                    "Expected argument #{index} to be an EnumItem, got userdata",
                                )));
                            }
                        } else {
                            return Err(LuaError::Message(format!(
                                "Expected argument #{} to be an EnumItem, got {}",
                                index,
                                conversion_name(arg)
                            )));
                        }
                    }

                    Ok(Axes { x, y, z })
                })(),
            )
        };

        TableBuilder::new(lua)?.with_function("new", axes_new)?.build_readonly()
    }
}

impl Members for Axes {
    const MEMBERS: &'static [Member] = &[
        Member::get(&["X"], |lua, args| {
            let this = &args.receiver::<Axes>()?;
            (this.x).results(lua)
        }),
        Member::get(&["Y"], |lua, args| {
            let this = &args.receiver::<Axes>()?;
            (this.y).results(lua)
        }),
        Member::get(&["Z"], |lua, args| {
            let this = &args.receiver::<Axes>()?;
            (this.z).results(lua)
        }),
        Member::get(&["Left"], |lua, args| {
            let this = &args.receiver::<Axes>()?;
            (this.x).results(lua)
        }),
        Member::get(&["Right"], |lua, args| {
            let this = &args.receiver::<Axes>()?;
            (this.x).results(lua)
        }),
        Member::get(&["Top"], |lua, args| {
            let this = &args.receiver::<Axes>()?;
            (this.y).results(lua)
        }),
        Member::get(&["Bottom"], |lua, args| {
            let this = &args.receiver::<Axes>()?;
            (this.y).results(lua)
        }),
        Member::get(&["Front"], |lua, args| {
            let this = &args.receiver::<Axes>()?;
            (this.z).results(lua)
        }),
        Member::get(&["Back"], |lua, args| {
            let this = &args.receiver::<Axes>()?;
            (this.z).results(lua)
        }),
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<Axes>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<Axes>()?, ())?.results(lua)
        }),
    ];
}

impl fmt::Display for Axes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let write = make_list_writer();
        write(f, self.x, "X")?;
        write(f, self.y, "Y")?;
        write(f, self.z, "Z")?;
        Ok(())
    }
}

impl From<DomAxes> for Axes {
    fn from(v: DomAxes) -> Self {
        let bits = v.bits();
        Self { x: (bits & 1) == 1, y: ((bits >> 1) & 1) == 1, z: ((bits >> 2) & 1) == 1 }
    }
}

impl From<Axes> for DomAxes {
    fn from(v: Axes) -> Self {
        let mut bits = 0;
        bits += v.x as u8;
        bits += (v.y as u8) << 1;
        bits += (v.z as u8) << 2;
        DomAxes::from_bits(bits).expect("Invalid bits")
    }
}
