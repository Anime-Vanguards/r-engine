use crate::bindings::*;

use rbx_dom_weak::types::Variant as DomValue;

use crate::instance::Instance;

/**
    Gets or creates the instance child with the given reference prop name and class name.

    Note that the class name here must be an exact match, it is not checked using `IsA`.

    The instance may be in one of several states but this function will guarantee that the
    property reference is correct and that the instance exists after it has been called:

    1. Instance exists as property ref - just return it
    2. Instance exists under workspace but not as a property ref - save it and return it
    3. Instance does not exist - create it, save it, then return it
*/
pub(crate) fn get_or_create_property_ref_instance(
    this: &Instance,
    prop_name: &'static str,
    class_name: &'static str,
) -> LuaResult<Instance> {
    if let Some(DomValue::Ref(inst_ref)) = this.get_property(prop_name)
        && let Some(inst) = Instance::new_opt(inst_ref)
    {
        return Ok(inst);
    }
    if let Some(inst) = this.find_child(|child| child.class == class_name) {
        this.set_property(prop_name, DomValue::Ref(inst.dom_ref));
        Ok(inst)
    } else {
        let inst = Instance::new_orphaned(class_name);
        inst.set_parent(Some(*this));
        this.set_property(prop_name, DomValue::Ref(inst.dom_ref));
        Ok(inst)
    }
}
