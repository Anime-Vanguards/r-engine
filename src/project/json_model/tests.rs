#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;
use crate::project::ModelPlan;

#[test]
fn ignored_fields_still_obey_the_model_and_metadata_depth_limit() {
    let depth = crate::project::data_files::MAX_DEPTH;
    let nested = format!("{}0{}", "[".repeat(depth), "]".repeat(depth));
    let model = |value: &str| format!(r#"{{"className":"Folder","ignored":{value}}}"#);
    let meta = |value: &str| format!(r#"{{"ignored":{value}}}"#);
    assert!(decode(model("[0]").as_bytes(), "Top").unwrap().is_some());
    let error = decode(model(&nested).as_bytes(), "Top").err().expect("accepted an over-limit model");
    assert!(error.contains("nests more than 1000 levels"), "{error}");
    for directory in [false, true] {
        Meta::read(meta("[0]").as_bytes(), directory).unwrap();
        let error = Meta::read(meta(&nested).as_bytes(), directory).err().expect("accepted over-limit metadata");
        assert!(crate::project::data_files::is_too_deep(&error), "{error}");
    }
}

#[test]
fn ignored_fields_still_require_utf8_in_metadata() {
    for directory in [false, true] {
        let error = Meta::read(b"{\"ignored\":\"\xff\"}", directory).err().expect("accepted invalid UTF-8");
        assert!(error.contains("UTF-8"), "{error}");
    }
}

#[test]
fn public_decode_keeps_binary_string_attributes() {
    let dom = decode(br#"{"className":"Folder","attributes":{"Label":"hi"}}"#, "Top").unwrap().unwrap();
    let instance = dom.get_by_ref(dom.root().children()[0]).unwrap();
    let Some(Variant::Attributes(attrs)) = instance.properties.get(&rbx_dom_weak::ustr("Attributes")) else { panic!("missing Attributes") };
    assert_eq!(attrs.get("Label"), Some(&Variant::BinaryString(b"hi".to_vec().into())));
}

/// Simple models and meta files (no regular properties, only Bool/Float64/String attributes) bypass the `rbx_binary`
/// roundtrip while producing the exact same `ModelPlan` as `written()`. Non-simple models/metas (regular properties,
/// explicit Variant attributes, invalid values) still go through `written()`.
#[test]
fn simple_model_and_meta_bypass_matches_rbx_binary_roundtrip() {
    let reflection = Reflection::shared().unwrap();
    let cases = [
        r#"{"className":"RemoteEvent"}"#,
        r#"{"className":"RemoteEvent","id":"rem-1","attributes":{"Count":42,"Enabled":true,"Label":"hello","Neg":-0.5}}"#,
        r#"{"className":"Folder","children":[{"name":"Inner","className":"BindableEvent","attributes":{"Flag":false,"Text":"a\nb"}}]}"#,
        r#"{"className":"Part","attributes":{"Tag":"simple"}}"#,
        r#"{"className":"UnknownCustomClass"}"#,
    ];
    for json in cases {
        let (dom_fast, id) = decode_with_id(json.as_bytes(), "Top").unwrap().unwrap();
        assert_eq!(top_id(json.as_bytes()), id);
        let model: JsonModel = super::super::data_files::read_json_as(json.as_bytes()).unwrap();
        assert_eq!(id, model.id);
        let (builder, simple) = build(model, "Top".to_string()).unwrap();
        assert!(simple, "expected simple fast path for {json}");
        let dom_ref = written(builder).unwrap();
        let plan_fast = ModelPlan::new(&reflection, &dom_fast, dom_fast.root().children());
        let plan_ref = ModelPlan::new(&reflection, &dom_ref, dom_ref.root().children());
        assert_eq!(format!("{plan_fast:?}"), format!("{plan_ref:?}"), "ModelPlan mismatch for {json}");
    }
    // A class without a stored Attributes property must report the same error, even in a child.
    for (json, property) in [
        (r#"{"className":"UnknownCustomClass","attributes":{"X":1,"Y":"ok"}}"#, "UnknownCustomClass.Attributes"),
        (r#"{"className":"Object","attributes":{"X":1}}"#, "Object.Attributes"),
        (r#"{"className":"Folder","children":[{"className":"Object","attributes":{"X":1}}]}"#, "Object.Attributes"),
    ] {
        let err = decode_with_id(json.as_bytes(), "Top").unwrap_err();
        assert!(err.contains(property), "unexpected error: {err}");
    }
    // Regular properties or non-simple explicit attributes must NOT skip rbx_binary roundtrip
    for json in [
        r#"{"className":"Part","properties":{"Position":[1,2,3],"Color":[1,0,0]}}"#,
        r#"{"className":"RemoteEvent","attributes":{"Tint":{"Color3":[0.5,0.25,0.1]}}}"#,
    ] {
        let model: JsonModel = super::super::data_files::read_json_as(json.as_bytes()).unwrap();
        let (_, simple) = build(model, "Top".to_string()).unwrap();
        assert!(!simple, "expected rbx_binary roundtrip for {json}");
    }
    // Meta simple fast path matches written()
    let meta_bytes = br#"{"ignoreUnknownInstances":true,"attributes":{"Feature":7,"Active":true,"Name":"hero"}}"#;
    let meta_fast = Meta::read(meta_bytes, false).unwrap().model("ModuleScript", "Mod").ok().unwrap();
    let mut builder = InstanceBuilder::new("ModuleScript").with_name("Mod");
    let mut attrs = Attributes::new();
    attrs.insert("Active".into(), Variant::Bool(true));
    attrs.insert("Feature".into(), Variant::Float64(7.0));
    attrs.insert("Name".into(), Variant::String("hero".into()));
    builder.add_property("Attributes", attrs);
    let meta_ref = written(builder).unwrap();
    let plan_fast = ModelPlan::new(&reflection, &meta_fast, meta_fast.root().children());
    let plan_ref = ModelPlan::new(&reflection, &meta_ref, meta_ref.root().children());
    assert_eq!(format!("{plan_fast:?}"), format!("{plan_ref:?}"));
}
