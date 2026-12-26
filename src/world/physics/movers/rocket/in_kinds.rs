//! What the crate `kinds` has of `world::physics::movers::rocket`, which itself is in `engine`



#[derive(Default)]
#[doc(hidden)]
pub struct Flight {
    #[doc(hidden)]
    pub reached: bool,
    #[doc(hidden)]
    pub checked_frame: Option<u64>,
}

impl Flight {
    pub fn check_after_frame(&mut self, frame: u64) -> bool { self.checked_frame.replace(frame) != Some(frame) }
    pub fn reset(&mut self, reached: bool) { *self = Self { reached, ..Self::default() }; }
}
