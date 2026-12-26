//! What the crate `project` has of `record::encode`, which itself is in `record`



/// rbx-dom's descriptor of `class.property` (walking up the superclasses).
pub fn dom_property(class_name: &str, property: &str) -> Option<&'static rbx_reflection::PropertyDescriptor<'static>> {
    let database = rbx_reflection_database::get().ok()?;
    let mut current = database.classes.get(class_name);
    while let Some(class) = current {
        if let Some(descriptor) = class.properties.get(property) {
            return Some(descriptor);
        }
        current = class.superclass.and_then(|name| database.classes.get(name));
    }
    None
}
