use core::fmt;

use crate::bindings::*;
use rbx_dom_weak::types::{ColorSequence as DomColorSequence, ColorSequenceKeypoint as DomColorSequenceKeypoint};

use crate::exports::TableBuilder;

use crate::exports::LuaExportsTable;

use super::{
    super::*,
    Color3, ColorSequenceKeypoint,
    number_sequence::{check_sequence_times_then, sequence_keypoints},
};

/**
    An implementation of the [ColorSequence](https://create.roblox.com/docs/reference/engine/datatypes/ColorSequence) Roblox datatype.

    This implements all documented properties, methods & constructors of the `ColorSequence` class as of October 2025.
*/
#[derive(Debug, Clone, PartialEq)]
pub struct ColorSequence {
    pub(crate) keypoints: Vec<ColorSequenceKeypoint>,
}

impl LuaExportsTable for ColorSequence {
    const EXPORT_NAME: &'static str = "ColorSequence";

    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable> {
        let color_sequence_new: Call = |lua, args| {
            finish(
                lua,
                (|| {
                    if let (Ok(c0), Ok(c1)) =
                        (args.read::<Snapshot<Color3>>(lua, 1), args.read::<Snapshot<Color3>>(lua, 2))
                    {
                        super::charge_host_nanos(lua, super::datatype_price::COLOR_SEQUENCE_NEW);
                        Ok(ColorSequence {
                            keypoints: vec![
                                ColorSequenceKeypoint { time: 0.0, color: *c0 },
                                ColorSequenceKeypoint { time: 1.0, color: *c1 },
                            ],
                        })
                    } else if (args.len() == 1 || matches!(args.get(1), Some(LuaValue::Nil)))
                        && let Ok(color) = args.read::<Snapshot<Color3>>(lua, 1)
                    {
                        super::charge_host_nanos(lua, super::datatype_price::COLOR_SEQUENCE_NEW);
                        Ok(ColorSequence {
                            keypoints: vec![
                                ColorSequenceKeypoint { time: 0.0, color: *color },
                                ColorSequenceKeypoint { time: 1.0, color: *color },
                            ],
                        })
                    } else if let Some(LuaValue::Table(table)) = args.first() {
                        let mut keypoints: Vec<ColorSequenceKeypoint> =
                            sequence_keypoints(lua, table, "ColorSequence")?;
                        let count = i32::try_from(keypoints.len()).unwrap_or(i32::MAX / 64);
                        super::charge_host_nanos(
                            lua,
                            super::datatype_price::COLOR_SEQUENCE_TABLE
                                + super::datatype_price::COLOR_SEQUENCE_TABLE_KEYPOINT * count,
                        );
                        let times: Vec<f32> = keypoints.iter().map(|k| k.time).collect();
                        // (a colour outside 0 to 1 is refused, NaN let through: a client's, Roblox 0.747; prelude.luau keeps a colour
                        // given alone within them)
                        let outside = |c: f32| !(0.0..=1.0).contains(&c) && !c.is_nan();
                        check_sequence_times_then("ColorSequence", &times, || {
                            if keypoints.iter().any(|k| outside(k.color.r) || outside(k.color.g) || outside(k.color.b))
                            {
                                return Err(LuaError::Message("ColorSequence: color value out of range".to_string()));
                            }
                            Ok(())
                        })?;
                        let last = keypoints.len() - 1;
                        keypoints[0].time = 0.0;
                        keypoints[last].time = 1.0;
                        Ok(ColorSequence { keypoints })
                    } else {
                        Err(LuaError::Message(
                            // (with its full stop, as a playing client's: Studio 0.747, r-engine's datatype_errors.luau)
                            "ColorSequence.new(): table expected.".to_string(),
                        ))
                    }
                })(),
            )
        };

        TableBuilder::new(lua)?.with_function("new", color_sequence_new)?.build_readonly()
    }
}

impl Members for ColorSequence {
    const MEMBERS: &'static [Member] = &[
        // (a new table of new keypoints on every read)
        Member::get(&["Keypoints"], |lua, args| {
            let this = &args.receiver::<ColorSequence>()?;

            super::charge_host_nanos(
                lua,
                super::datatype_price::keypoints_read(super::datatype_price::COLOR_KEYPOINTS, this.keypoints.len()),
            );
            (this.keypoints.clone()).results(lua)
        }),
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<ColorSequence>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<ColorSequence>()?, ())?.results(lua)
        }),
    ];
}

impl fmt::Display for ColorSequence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // each keypoint as it prints alone, one after another (Studio 0.744)
        for keypoint in &self.keypoints {
            write!(f, "{keypoint}")?;
        }
        Ok(())
    }
}

impl From<DomColorSequence> for ColorSequence {
    fn from(v: DomColorSequence) -> Self {
        Self { keypoints: v.keypoints.iter().copied().map(ColorSequenceKeypoint::from).collect() }
    }
}

impl From<ColorSequence> for DomColorSequence {
    fn from(v: ColorSequence) -> Self {
        Self { keypoints: v.keypoints.iter().copied().map(DomColorSequenceKeypoint::from).collect() }
    }
}
