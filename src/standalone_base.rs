//! Run the work clock, client profile and value tests against Base without building the rest of the engine.

#![cfg(test)]

use r_engine_base::{dom::in_base::InstanceId, reflection};

mod test_temp;

mod client_profile {
    use r_engine_base::client_profile::*;
    mod tests;
}

mod cost {
    use r_engine_base::cost::*;
    use r_engine_base::reflection::{ClassId, Reflection};
    mod tests;
    include!("cost/kept_tests.rs");
}

mod value {
    use r_engine_base::reflection::Reflection;
    use r_engine_base::value::*;
    mod tests;
}
