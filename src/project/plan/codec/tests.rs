#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;
use rbx_dom_weak::{InstanceBuilder, WeakDom};

/// A plan read back from its bytes is the plan written, and other keys or cut bytes read nothing.
#[test]
fn plans_read_back_from_their_bytes() {
    let reflection = crate::Reflection::shared().unwrap();
    let mut model = WeakDom::new(InstanceBuilder::new("DataModel"));
    let root = model.root_ref();
    let rig = model.insert(root, InstanceBuilder::new("Model").with_name("Rig").with_property("Scale", Variant::Float32(0.5)));
    let torso = model.insert(
        rig,
        InstanceBuilder::new("Part")
            .with_name("Torso")
            .with_property("Size", dom::Vector3::new(2.0, 2.0, 1.0))
            .with_property("CFrame", dom::CFrame::new(dom::Vector3::new(0.0, -0.0, 3.0), dom::Matrix3::identity()))
            .with_property("Color", dom::Color3uint8::new(10, 20, 30))
            .with_property("Tags", dom::Tags::from(vec!["Hazard".to_string()])),
    );
    model.insert(torso, InstanceBuilder::new("Attachment").with_name("Grip").with_property("SomethingUnmodeled", Variant::Int64(7)));
    let emitter = model.insert(torso, InstanceBuilder::new("ParticleEmitter").with_name("Sparks"));
    model.get_by_ref_mut(emitter).unwrap().properties.insert("Size".into(), Variant::NumberSequence(dom::NumberSequence { keypoints: vec![dom::NumberSequenceKeypoint::new(0.0, 1.0, 0.0), dom::NumberSequenceKeypoint::new(1.0, 0.0, 0.5)] }));
    let plan = ModelPlan::new(&reflection, &model, model.root().children());
    let bytes = plan.encode(b"key").expect("encodable");
    let read = ModelPlan::decode(&bytes, b"key").expect("read back");
    assert_eq!(format!("{plan:?}"), format!("{read:?}"));
    assert!(ModelPlan::decode(&bytes, b"other").is_none(), "another key");
    assert!(ModelPlan::decode(&bytes[..bytes.len() - 1], b"key").is_none(), "cut short");
    // a mapped file is read in place, as the same plan
    let file = std::env::temp_dir().join(format!("r-engine-plan-test-{}.plan", std::process::id()));
    std::fs::write(&file, &bytes).unwrap();
    if let Some(mapping) = Mapping::open(&file) {
        let mapped = ModelPlan::decode_mapped(mapping, b"key").expect("mapped");
        assert_eq!(format!("{plan:?}"), format!("{mapped:?}"));
        assert!(matches!(mapped.nodes, Array::Mapped { .. }) && matches!(mapped.unmodeled.entries, Array::Mapped { .. }));
        let compacted = mapped.compacted();
        assert!(matches!(compacted.props, Array::Mapped { .. }), "kept in place");
        drop(compacted);
    }
    let _ = std::fs::remove_file(&file);
}
