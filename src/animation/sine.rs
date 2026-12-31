// The sine and cosine here are ported from AOCL-LibM, src/isa/avx2/gas/sinf_fma3.S and cosf_fma3.S with
// src/isa/avx2/include/trig_func.h, at commit 155b5ab00879dd0d4fcf89aa602415ced5546218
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

//! A float32 sine and cosine with the digits of the Windows C runtime's `sinf` and `cosf`, the same on every platform. Those round
//! about 0.1 % of their results another way than double precision does, and an AnimationConstraint's turn shows it
//! (studio_anim_sequence_edges, constraint packed 15).
//!
//! The steps and constants are AOCL-LibM's, the products not fused: on 1.8 million inputs from -1000 to 1000 the results are those of
//! calls to `sinf` and `cosf`. Its other reduction, for angles past 5,000,000 rad, is left out: no turn is that large.

/// Below this an angle needs one term past itself.
const SMALL: f64 = 1.0 / 128.0;

// CFrame and degree writes share the animation kernels (Studio 0.751, cframe_order).
// For angles beyond their reduction range leave argument reduction to the host.
#[inline]
pub(crate) fn sin_cos(angle: f32) -> (f32, f32) {
    if cfg!(target_os = "windows") || !angle.is_finite() || angle.abs() >= 5_000_000.0 {
        (angle.sin(), angle.cos())
    } else {
        (sine(angle), cosine(angle))
    }
}

pub fn sine(angle: f32) -> f32 {
    let size = (angle as f64).abs();
    let turned = if size < SMALL {
        size - size * size * size * (1.0 / 6.0)
    } else {
        let (quarter, rest) = reduced(size);
        let part = if quarter & 1 == 0 { near_sine(rest) } else { near_cosine(rest) };
        if quarter & 2 == 0 { part } else { -part }
    };
    (if angle.is_sign_negative() { -turned } else { turned }) as f32
}

pub fn cosine(angle: f32) -> f32 {
    let size = (angle as f64).abs();
    if size < SMALL {
        return (1.0 - size * (size * 0.5)) as f32;
    }
    let (quarter, rest) = reduced(size);
    let part = if quarter & 1 == 0 { near_cosine(rest) } else { near_sine(rest) };
    (if (quarter + 1) & 2 == 0 { part } else { -part }) as f32
}

/// The quarter turn nearest to an angle of `size`, 0 to 3, and what is left, up to an eighth of a turn either way.
fn reduced(size: f64) -> (u32, f64) {
    const QUARTER: f64 = f64::from_bits(0x3ff9_21fb_5440_0000);
    const QUARTER_TAIL: f64 = f64::from_bits(0x3dd0_b461_1a62_6331);
    if size <= std::f64::consts::FRAC_PI_4 {
        return (0, size);
    }
    let quarters = (size * std::f64::consts::FRAC_2_PI + 0.5).trunc();
    (quarters as u32 & 3, (size - quarters * QUARTER) - quarters * QUARTER_TAIL)
}

fn near_sine(x: f64) -> f64 {
    const TERMS: [f64; 4] = [
        f64::from_bits(0xbfc5_5555_5555_5555),
        f64::from_bits(0x3f81_1111_1111_0bb3),
        f64::from_bits(0xbf2a_01a0_19e8_3e5c),
        f64::from_bits(0x3ec7_1de3_796c_de01),
    ];
    let squared = x * x;
    x + squared * x * (TERMS[0] + squared * (TERMS[1] + squared * (TERMS[2] + squared * TERMS[3])))
}

fn near_cosine(x: f64) -> f64 {
    const TERMS: [f64; 4] = [
        f64::from_bits(0x3fa5_5555_5555_5555),
        f64::from_bits(0xbf56_c16c_16c1_6967),
        f64::from_bits(0x3efa_01a0_19f4_ec91),
        f64::from_bits(0xbe92_7e4f_a17f_667b),
    ];
    let squared = x * x;
    (1.0 - squared * 0.5) + squared * squared * (TERMS[0] + squared * (TERMS[1] + squared * (TERMS[2] + squared * TERMS[3])))
}
