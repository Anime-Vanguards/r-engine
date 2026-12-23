//! What the crate `kinds` has of `gui::features`, which itself is in `gui`



/// What a text object's OpenTypeFeatures turns on and off, a bit a feature in [`SUPPORTED`]'s order. A string with an entry that can't
/// be applied changes nothing: "zero,onum" is drawn as "" is (Roblox 0.751, ui-text/opentype-features-drawn, where "zero" draws
/// SourceSans' and BuilderSans' slashed zero and "-liga" the f, f and i of "office" apart).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Features {
    #[doc(hidden)]
    pub on: u8,
    #[doc(hidden)]
    pub off: u8,
}

impl Features {
    /// Whether it leaves every feature as the font's own text has it
    pub fn is_default(self) -> bool {
        self == Features::default()
    }

    /// The value as a cache keys it
    pub fn bits(self) -> u64 {
        u64::from(self.off) << 8 | u64::from(self.on)
    }
}
