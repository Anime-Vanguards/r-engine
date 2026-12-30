//! Run the work clock, client profile and value tests against Base, Project and VM without building the rest of the engine.

#![cfg(test)]

use r_engine_base::ids::InstanceId;
use r_engine_vm::reflection;

mod test_temp;

mod client_profile {
    use r_engine_project::client_profile::*;
    mod tests;
}

mod cost {
    use r_engine_vm::cost::*;
    use r_engine_vm::reflection::{ClassId, Reflection};
    mod tests;
    include!("cost/kept_tests.rs");
}

mod value {
    use r_engine_vm::reflection::Reflection;
    use r_engine_vm::value::*;
    mod tests;
}
