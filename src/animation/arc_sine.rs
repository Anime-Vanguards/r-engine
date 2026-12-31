// The arcsine here is ported from AOCL-LibM, src/ref/asinf.c at commit 155b5ab00879dd0d4fcf89aa602415ced5546218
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

//! CFrame Euler angles use the same rational approximation as animation's arccosine.
//! As there, fuse each polynomial step. Fuse the reconstruction too: all two million
//! sampled inputs then agree with the Windows runtime, including asin(sin(0.4f)).

use super::arc_cosine::rational;

pub(super) fn arc_sine(x: f32) -> f32 {
    let size = x.abs();
    if cfg!(target_os = "windows") || size >= 1.0 || x.is_nan() {
        return x.asin();
    }
    if size < 1.0 / 16384.0 {
        return x;
    }
    if size < 0.5 {
        return x.mul_add(rational(x * x), x);
    }

    // asin(x) = pi/2 - 2 asin(sqrt((1-x)/2)). Split the root and pi/2 for the subtraction.
    const EIGHTH_TURN: f32 = f32::from_bits(0x3f49_0fda);
    const QUARTER_TAIL: f32 = f32::from_bits(0x33a2_2168);
    let squared = 0.5 * (1.0 - size);
    let root = squared.sqrt();
    let head = f32::from_bits(root.to_bits() & 0xffff_0000);
    let tail = (squared - head * head) / (root + head);
    let low = (2.0 * root).mul_add(rational(squared), 2.0 * tail - QUARTER_TAIL);
    let high = EIGHTH_TURN - 2.0 * head;
    (EIGHTH_TURN - (low - high)).copysign(x)
}
