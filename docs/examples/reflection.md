```
use r_engine::reflection::{Reflection, ReflectedMember};

let reflection = Reflection::shared().unwrap();
let part = reflection.class_id("Part").unwrap();
// a property's group in the Properties panel, and deprecation
let anchored = reflection.class_property(part, reflection.name_id("Anchored").unwrap()).unwrap();
assert_eq!(anchored.category(), Some("Part"));
let brick_color = reflection.member_by_name("Part", "brickColor").unwrap();
assert_eq!(brick_color.deprecation_message(), Some("Use `BrickColor` instead."));
// a method's parameters, defaults and permits
let find = reflection.class_method(part, reflection.name_id("FindFirstChild").unwrap()).unwrap();
let recursive = &find.parameters[1];
assert_eq!((&*recursive.name, &*recursive.type_info.script, recursive.default_text().as_deref()), ("recursive", "boolean", Some("false")));
assert!(find.permits.allows("Call") && find.callable_in_parallel());
// every member, own and inherited: Object's first, then Instance's
for member in reflection.members(part) {
    match member {
        ReflectedMember::Property(property) => println!("{} {}", reflection.name(property.name), property.script_type_name),
        ReflectedMember::Method(method) => println!("{}({} parameters)", reflection.name(method.name), method.parameters.len()),
        other => println!("{:?} {}", other.kind(), reflection.name(other.name())),
    }
}
```
