//! What the crate `kinds` has of `lua::types`, which itself is in `script`

use super::*;
use crate::reflection::EnumId;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct LEnumItem(pub EnumItemId);
pub struct LEnum(pub EnumId);
/// A script's RBXScriptSignal: the signal's slot and the slot's generation when the value was made
/// (a freed instance's signal slots are reused: `raw_signal_of`)
pub struct LSignal(pub SignalId, pub u32);
pub struct LFont(pub RefCell<FontValue>);

#[derive(Clone, Copy, Debug)]
pub struct RandomState {
    #[doc(hidden)]
    pub state: u64,
}

/// Every Random a run made, in the order made, while it lives: Context.ReseedRandoms restarts each from
/// the run's seed and its place in that order (a Random made before a checkpoint is every run's).
#[derive(Default)]
pub struct RandomRegistry {
    made: u64,
    live: Vec<(u64, std::rc::Weak<Cell<RandomState>>)>,
}

impl RandomRegistry {
    #[doc(hidden)]
    pub fn add(&mut self, state: &Rc<Cell<RandomState>>) {
        if self.live.len() >= 64 && self.live.len().is_power_of_two() {
            self.live.retain(|(_, weak)| weak.strong_count() > 0);
        }
        self.live.push((self.made, Rc::downgrade(state)));
        self.made += 1;
    }

    /// Restarts every live Random from `seed` and the order it was made in (as Random.new(n) starts:
    /// `n` mixes both into 52 bits); how many it restarted
    pub fn reseed(&mut self, seed: f64) -> usize {
        self.live.retain(|(_, weak)| weak.strong_count() > 0);
        let base = seed.to_bits();
        for (made, weak) in &self.live {
            if let Some(state) = weak.upgrade() {
                state.set(seed_random(mix_seed(base, *made)));
            }
        }
        self.live.len()
    }
}

/// splitmix64 of the seed's bits and an ordinal, as a whole number below 2^52
fn mix_seed(base: u64, ordinal: u64) -> f64 {
    let mut z = base ^ ordinal.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 12) as f64
}

// Random: Luau's math.random generator (PCG32), one state per object (measured: Random.new(7)
// NextNumber 0.87370859248613331, NextInteger(1, 100) 2, ...).

const MULTIPLIER: u64 = 6364136223846793005;
const INCREMENT: u64 = 105;
#[doc(hidden)]
pub const TWO32: f64 = 4294967296.0;

impl RandomState {
    #[doc(hidden)]
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        xorshifted.rotate_right((old >> 59) as u32)
    }

    /// ldexp(lo | hi << 32, -64) from two draws (lo first): the double conversion rounds once.
    #[doc(hidden)]
    pub fn next_unit(&mut self) -> f64 {
        let low = self.next_u32() as f64;
        let high = self.next_u32() as f64;
        (high * TWO32 + low) / 18446744073709551616.0
    }

    /// NextNumber: the bounds in order, then `min * (1 - u) + max * u` (measured in a playing client, Studio 0.744,
    /// tools/parity/probes/random.luau: 30 of 30 draws, where `min + (max - min) * u` matched 22; NextNumber(5, 1)
    /// draws from [1, 5]).
    #[doc(hidden)]
    pub fn next_number(&mut self, min: f64, max: f64) -> f64 {
        let (low, high) = if min > max { (max, min) } else { (min, max) };
        let unit = self.next_unit();
        low * (1.0 - unit) + high * unit
    }

    /// NextInteger: each bound as a C cast makes it a 64-bit integer (toward zero, so -1.5 is -1; NaN, infinities and
    /// values out of range the least one), in order, and `count` = high - low + 1 values. Up to 2^32 - 2 values take one
    /// draw, `low + (count * draw >> 32)`, as math.random does; from 2^32 - 1 values on, two draws make one 64-bit number
    /// `x` (the first draw its low half, as for NextNumber), and the value is `low` plus the high half of `count * x`
    /// from 32-bit halves, leaving out the product of the two low halves: `ch*xh + (ch*xl >> 32) + (cl*xh >> 32)`,
    /// rounded to a double (measured in a playing client, Studio 0.747, tools/parity/probes/random.luau: the draw counts
    /// from 2^32 - 3 to 2^32 + 1 values, 31 wide ranges for 20 seeds, 300 random calls, and 15 fractional bounds,
    /// negative and reversed, for 2 seeds, where flooring them gave another value or draw count for 9; before that
    /// 2,048 two-draw values of 32 seeds and 64 ranges, where the float interpolation r-engine used matched 1,235 and the
    /// exact 128-bit product 1,211, and 1,000 random calls).
    #[doc(hidden)]
    pub fn next_integer(&mut self, min: f64, max: f64) -> f64 {
        let (mut low, mut high) = (int64_cast(min), int64_cast(max));
        if low > high {
            std::mem::swap(&mut low, &mut high);
        }
        // (at most 2^64 - 1023 values: the widest bounds are -2^63 and 2^63 - 1024)
        let count = (high as i128 - low as i128 + 1) as u64;
        if count < u32::MAX as u64 {
            let offset = (count * self.next_u32() as u64) >> 32;
            return low.wrapping_add(offset as i64) as f64;
        }
        let (x_low, x_high) = (self.next_u32() as u64, self.next_u32() as u64);
        let (count_low, count_high) = (count & 0xFFFF_FFFF, count >> 32);
        // (below 2^64: each product is under 2^64 - 2^33 + 2, each shifted one under 2^32)
        let offset = count_high * x_high + ((count_high * x_low) >> 32) + ((count_low * x_high) >> 32);
        low.wrapping_add(offset as i64) as f64
    }
}

/// A double as a C cast to a 64-bit integer makes it on x86-64: toward zero, the least integer when out of range.
fn int64_cast(value: f64) -> i64 {
    if (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&value) {
        value as i64
    } else {
        i64::MIN
    }
}

/// The 64-bit number Random.new(seed) seeds with: the seed toward zero as a two's complement integer; a seed of 2^53 or
/// more either way, infinities too, is 0, and NaN (any payload) 0x8000000000000000, as a C cast makes it (measured in a
/// playing client, Studio 0.747, tools/parity/probes/random.luau Random-seeds-*: 41 of 41 seeds in an exploratory
/// capture, where r-engine's wrapped bits gave other streams from 2^53 up, and -1's for NaN and -inf, and zeros for inf).
fn seed_bits(seed: f64) -> u64 {
    if seed.is_nan() {
        1 << 63
    } else if seed.abs() >= 9_007_199_254_740_992.0 {
        0
    } else {
        seed as i64 as u64
    }
}

/// Measured seeding (pcg32_seed): s = 0; step; s += the seed's bits; step.
pub fn seed_random(seed: f64) -> RandomState {
    let mut random = RandomState { state: 0 };
    random.next_u32();
    random.state = random.state.wrapping_add(seed_bits(seed));
    random.next_u32();
    random
}
