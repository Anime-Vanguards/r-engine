//! Exercise the engine's animation math without building the virtual machine.

#![cfg(test)]

#[path = "../../src/sort/order.rs"]
mod sort;

#[path = "../../src/animation"]
pub mod animation {
    mod arc_cosine;
    #[path = "keys.rs"]
    pub mod curve;
    pub mod sampling;
    mod sine;
    pub mod turns;

    #[path = "curve_value_tests.rs"]
    mod curve_tests;
}
