use super::*;

/// Only a userdata of the Instance tag, with data, has a slot to read: another userdata whose metatable's __type is
/// "Instance" (or one with no data) is named like an Instance still waiting for its class, but nothing is read from it
#[test]
fn only_an_instances_own_userdata_has_a_slot_read() {
    let tag = crate::lua::raw::INSTANCE_TAG;
    let impostor = vm::Object { tt: vm::T_USERDATA, tag: tag + 1, data: std::ptr::null_mut(), type_name: Some("Instance".into()) };
    assert_eq!(object_name(&impostor, tag, None), UNRESOLVED_INSTANCE);
    assert_eq!(instance_slot(&impostor, tag), None);
    let empty = vm::Object { tt: vm::T_USERDATA, tag, data: std::ptr::null_mut(), type_name: None };
    assert_eq!(instance_slot(&empty, tag), None);
    assert_eq!(instance_slot(&vm::Object { tt: vm::T_STRING, tag, data: std::ptr::null_mut(), type_name: None }, tag), None);
    let mut payload = [7u32, 3, 0, 0];
    let real = vm::Object { tt: vm::T_USERDATA, tag, data: payload.as_mut_ptr() as *mut c_void, type_name: None };
    assert_eq!(instance_slot(&real, tag), Some((7, 3)));
    let resolve = |index: u32, generation: u32| (index == 7 && generation == 3).then(|| "Part".to_string());
    assert_eq!(object_name(&real, tag, Some(&resolve)), "userdata: Instance Part");
    assert_eq!(object_name(&real, tag, None), UNRESOLVED_INSTANCE);
}
