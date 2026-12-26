use super::*;
use crate::reflection::{K, NameId};

#[test]
fn decodes_dump_defaults() {
    let reflection = Reflection::shared().unwrap();
    let frame = reflection.class_by_name("Frame").unwrap();
    let defaults = frame.raw_defaults.as_ref().unwrap();
    let color = decode_default(&reflection, &defaults[&(K::BackgroundColor3 as NameId)]).unwrap();
    let Value::Color3(color) = color else { panic!() };
    assert_eq!(color.r, 0.6392157077789307f64 as f32);
    let mode = decode_default(&reflection, &defaults[&(K::BorderMode as NameId)]).unwrap();
    assert_eq!(mode.as_enum(), reflection.enum_item("BorderMode", "Outline"));
    let size = decode_default(&reflection, &defaults[&(K::Size as NameId)]).unwrap();
    assert!(size.as_udim2().is_some());
    // (writing NaN over NaN fires Changed again in Roblox: tools/parity/probes/changed.luau)
    assert!(!Value::Number(f64::NAN).same(&Value::Number(f64::NAN)));
    assert!(Value::Number(0.0).same(&Value::Number(-0.0)));
    assert!(!Value::Number(0.0).same(&Value::Bool(false)));
}
