//! Imports for the animation tests in tests/animation, matching the engine's test crates.

pub use crate::math::curve;

#[path = "animation/curve_value_tests.rs"]
mod curve_tests;

mod arc_cosine {
    use crate::math::arc_cosine::arc_cosine;
    mod tests {
        include!("animation/arc_cosine/tests.rs");
    }
}

pub mod sampling {
    pub use crate::math::sampling::*;
    use crate::math::turns;
    use glam::{Quat, Vec3A};
    mod tests {
        include!("animation/sampling/tests.rs");
    }
}

mod sine {
    use crate::math::sine::{cosine, sine};
    mod tests {
        include!("animation/sine/tests.rs");
    }
}

pub mod turns {
    pub use crate::math::turns::*;
    mod tests {
        include!("animation/turns/tests.rs");
    }
}
