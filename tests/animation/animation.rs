//! Exercise the engine's animation math without building the virtual machine.

#![cfg(test)]

#[path = "../../src/sort/order.rs"]
mod sort;

#[path = "../../src/animation"]
mod math {
    pub mod arc_cosine;
    #[path = "keys.rs"]
    pub mod curve;
    pub mod sampling;
    pub mod sine;
    pub mod turns;
}

#[path = "../../src/standalone_animation.rs"]
pub mod animation;
