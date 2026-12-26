//! In an open world only the current fine tick may be known to be
//! independent. Take targets from the actual motor rows after sensing and
//! contact gathering. Other bodies, including other rigs, step normally.
use glam::Vec3;
use crate::world::physics::body::BodyId;


#[derive(Default)]
#[doc(hidden)]
pub struct Ticks {
    #[doc(hidden)]
    pub spans: Vec<Span>,
    #[doc(hidden)]
    pub solved: Vec<Solved>,
}

#[derive(Default, Clone, Copy)]
#[doc(hidden)]
pub struct Span { #[doc(hidden)] pub start: usize, #[doc(hidden)] pub count: usize }

#[doc(hidden)]
pub struct Solved {
    #[doc(hidden)]
    pub body: BodyId,
    #[doc(hidden)]
    pub support: BodyId,
    #[doc(hidden)]
    pub linear: Vec3,
    #[doc(hidden)]
    pub spin: Vec3,
}

impl Span {
    #[doc(hidden)]
    pub fn include(&mut self, ordinal: usize) {
        if self.count == 0 { self.start = ordinal; }
        self.count += 1;
    }
}
