use super::*;
use crate::reflection::{K, NameId};

/// A map by text compares about one key a text as it is filled and read, whatever the texts are.
#[test]
fn a_text_map_compares_about_one_key_a_text() {
    use std::hash::BuildHasher;
    thread_local!(static COMPARED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
    #[derive(Clone, Eq)]
    struct Counted(Str);
    impl std::hash::Hash for Counted {
        fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
            self.0.hash(state);
        }
    }
    impl PartialEq for Counted {
        fn eq(&self, other: &Counted) -> bool {
            COMPARED.with(|count| count.set(count.get() + 1));
            self.0 == other.0
        }
    }
    let texts: Vec<Counted> = (0..4096u64)
        .map(|number| {
            let mut text = 0x243f_6a88_85a3_08d3u64.to_le_bytes().to_vec();
            text.extend(number.to_le_bytes());
            Counted(Str::new(&text))
        })
        .collect();
    let plain = |text: &Counted| rustc_hash::FxBuildHasher.hash_one(text);
    assert!(texts.iter().all(|text| plain(text) == plain(&texts[0])));
    let mut map = TextMap::default();
    for (number, text) in texts.iter().enumerate() {
        assert_eq!(map.insert(text.clone(), number), None);
    }
    for (number, text) in texts.iter().enumerate() {
        assert_eq!(map.get(text), Some(&number));
    }
    let compared = COMPARED.with(std::cell::Cell::get);
    assert!(compared < 2 * 4096, "{compared} compares to fill and read a map of 4,096 texts");
}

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

#[test]
fn project_metadata_and_runtime_defaults_share_one_database() {
    let metadata = r_engine_base::reflection::Reflection::shared().unwrap();
    let runtime = Reflection::shared().unwrap();
    assert!(std::ptr::eq(&*metadata, runtime.metadata()));
    assert!(std::sync::Arc::ptr_eq(&runtime, &Reflection::shared().unwrap()));
    let frame = metadata.class_id("Frame").unwrap();
    let size = Reflection::name_id(&runtime, "Size").unwrap();
    let value = Reflection::default_value(&runtime, frame, size).unwrap();
    assert!(value.as_udim2().is_some());
    #[cfg(target_pointer_width = "64")]
    assert_eq!(size_of::<Value>(), 24);
}
