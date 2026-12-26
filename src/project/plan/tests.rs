use super::*;

/// A plan is a few arrays that cross threads; its values are distinct by their bits.
#[test]
fn plans_are_shared_and_values_distinct_by_bits() {
    fn shared<T: Send + Sync>() {}
    shared::<ModelPlan>();
    let mut key = Vec::new();
    assert!(value_key(&PlanVal::Number(0.0), &mut key));
    let zero = key.clone();
    assert!(value_key(&PlanVal::Number(-0.0), &mut key));
    assert_ne!(zero, key, "-0 is not 0");
    assert!(!variant_key(&Variant::Ray(dom::Ray::new(dom::Vector3::new(0.0, 0.0, 0.0), dom::Vector3::new(1.0, 0.0, 0.0))), &mut key), "floats a key leaves out");
}

/// Shared plan instantiation attaches `Props::Plan` backed by `Rc<PlanProps>` while preserving
/// unmodeled properties on the instantiated instances.
#[test]
fn instantiate_shared_uses_plan_props_and_preserves_unmodeled() {
    use rbx_dom_weak::{InstanceBuilder, types::BinaryString};

    let dom = WeakDom::new(
        InstanceBuilder::new("DataModel")
            .with_child(
                InstanceBuilder::new("Part")
                    .with_name("PlainPart")
                    .with_property("Transparency", Variant::Float32(0.5)),
            )
            .with_child(
                InstanceBuilder::new("MeshPart")
                    .with_name("CollMesh")
                    .with_property("PhysicalConfigData", Variant::BinaryString(BinaryString::from(b"CSGPHS".to_vec()))),
            ),
    );

    let engine = Engine::new(crate::Options::default()).unwrap();
    let plan = Arc::new(ModelPlan::new(&engine.reflection, &dom, dom.root().children()));
    let ids = plan.instantiate_shared(&engine, None);
    let state = engine.state.borrow();
    assert!(matches!(state.dom.at(ids[0]).props(), crate::dom::Props::Plan(..)), "instantiate_shared uses Props::Plan");
    assert!(state.dom.at(ids[1]).cold().unmodeled.as_ref().and_then(|u| u.bytes("PhysicalConfigData")).is_some());
}
