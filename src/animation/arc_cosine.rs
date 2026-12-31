// The arccosine here is ported from AOCL-LibM, src/ref/acosf.c at commit 155b5ab00879dd0d4fcf89aa602415ced5546218
// (https://github.com/amd/aocl-libm-ose):
//
// Copyright (C) 2008-2022 Advanced Micro Devices, Inc. All rights reserved.
//
// Redistribution and use in source and binary forms, with or without modification,
// are permitted provided that the following conditions are met:
// 1. Redistributions of source code must retain the above copyright notice,
//    this list of conditions and the following disclaimer.
// 2. Redistributions in binary form must reproduce the above copyright notice,
//    this list of conditions and the following disclaimer in the documentation
//    and/or other materials provided with the distribution.
// 3. Neither the name of the copyright holder nor the names of its contributors
//    may be used to endorse or promote products derived from this software without
//    specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
// ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
// WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.
// IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT,
// INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
// BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA,
// OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
// WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
// ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
// POSSIBILITY OF SUCH DAMAGE.

//! A float32 arccosine with the digits of the Windows C runtime's `acosf`, the same on every platform. That function rounds about 2 %
//! of its results another way than double precision does, and the turns of a playing clip show it (studio_anim_limits, far: six
//! lines).
//!
//! The steps and constants are AOCL-LibM's. Its source as written differs from the C runtime on 0.3 % of evenly spread inputs, so each
//! product was tried fused with the sum that follows it and not, and the results compared with calls to `acosf`: with the rational
//! part's products fused, and the last one of the branch from 0.5 to 1, all 2.7 million inputs tried from -1 to 1 are alike.

pub fn arc_cosine(x: f32) -> f32 {
    const HALF_TURN: f64 = std::f64::consts::PI;
    const QUARTER_TURN: f64 = std::f64::consts::FRAC_PI_2;
    const QUARTER_TURN_TAIL: f64 = 6.123_233_995_736_766e-17;
    let x = x.clamp(-1.0, 1.0);
    let size = x.abs();
    if size < f32::from_bits(0x3280_0000) {
        return QUARTER_TURN as f32;
    }
    if size == 1.0 {
        return if x > 0.0 { 0.0 } else { HALF_TURN as f32 };
    }
    if size < 0.5 {
        let part = (x * rational(x * x)) as f64;
        return (QUARTER_TURN - (x as f64 - (QUARTER_TURN_TAIL - part))) as f32;
    }
    let squared = 0.5 * (1.0 - size);
    let root = squared.sqrt();
    let part = rational(squared);
    if x < 0.0 {
        return (HALF_TURN - 2.0 * (root as f64 + ((root * part) as f64 - QUARTER_TURN_TAIL))) as f32;
    }
    let head = f32::from_bits(root.to_bits() & 0xffff_0000);
    let tail = (squared - head * head) / (root + head);
    2.0 * head + (2.0 * root).mul_add(part, 2.0 * tail)
}

/// (arcsin(x) - x) / x for x² = `r`, up to x = 0.5.
#[allow(clippy::excessive_precision)]
pub(super) fn rational(r: f32) -> f32 {
    let above = (-0.003_961_374_378_484_764_85f32)
        .mul_add(r, -0.013_381_928_894_392_580_4)
        .mul_add(r, -0.056_529_868_320_184_521_2)
        .mul_add(r, 0.184_161_606_965_100_694_8);
    r * above / (-0.836_411_276_854_206_731_9f32).mul_add(r, 1.104_969_615_245_202_94)
}
