//! What the crate `gui` has of `gui::features`, which itself is in `gui`

use super::*;

/// Methods of `Features` that need what only this crate and those above it have
#[doc(hidden)]
pub trait FeaturesInGui: ::core::marker::Sized {
    /// The features `text` names. Of two entries for one feature the later counts (HarfBuzz's manual, hb_shape: "the value of the
    /// feature with the higher index takes precedence").
    fn of(text: &str) -> Features;
    /// Each feature it sets, as a shaper takes it: "zero" on, "-liga" off
    fn tags(self) -> impl Iterator<Item = &'static str>;
}

impl FeaturesInGui for Features {
    fn of(text: &str) -> Features {
        let mut features = Features::default();
        for (tag, value) in parse(text).unwrap_or_default() {
            let bit = SUPPORTED.iter().position(|known| *known == tag).map_or(0, |place| 1 << place);
            let on = value != 0;
            features.on = features.on & !bit | if on { bit } else { 0 };
            features.off = features.off & !bit | if on { 0 } else { bit };
        }
        features
    }

    fn tags(self) -> impl Iterator<Item = &'static str> {
        const OFF: [&str; 4] = ["-calt", "-liga", "-ss03", "-zero"];
        (0..SUPPORTED.len()).filter_map(move |place| {
            if self.on >> place & 1 == 1 { Some(SUPPORTED[place]) } else if self.off >> place & 1 == 1 { Some(OFF[place]) } else { None }
        })
    }
}
