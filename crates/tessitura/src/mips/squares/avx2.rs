// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::arch::x86_64::*;

use crate::avx2::{loaded_wide, stored_wide};
use crate::light::{Encoder, PARTS, ROWS};
use crate::mips::{Fold, Rule};

/// Eight texels of the level below at a time, by `Fold::squares`' own sums in their own order, lane for lane; how many
/// texels were made.
#[target_feature(enable = "avx2")]
pub(super) fn squares(fold: &Fold, top: &[[u8; 8]], under: &[[u8; 8]], out: &mut [[u8; 4]]) -> usize {
    let rules = &fold.rules.channels;
    let whole = |of: &dyn Fn(usize) -> bool| (0..4).filter(|&c| of(c)).fold(0u32, |mask, c| mask | 0xff << (8 * c));
    let major = whole(&|c| rules[c] == Rule::Majority);
    // A third axis of a normal is none.
    let dropped = fold.normals.map_or(0, |(a, b)| whole(&|c| rules[c] == Rule::Normal && c != a && c != b));
    let light = Light { light: &fold.light, encoder: Encoder::new() };
    let count = out.len() / 8 * 8;
    for ((out, top), under) in out.as_chunks_mut::<8>().0.iter_mut().zip(top.as_chunks::<8>().0).zip(under.as_chunks::<8>().0) {
        let (p, q) = apart(top);
        let (r, s) = apart(under);
        let samples = [p, q, r, s];
        // A square of one texel four times is that texel by every rule but a normal's, which is made of length one.
        let differ = _mm256_or_si256(_mm256_or_si256(_mm256_xor_si256(p, q), _mm256_xor_si256(p, r)), _mm256_xor_si256(p, s));
        if fold.normals.is_none() && _mm256_testz_si256(differ, differ) == 1 {
            store(out, p);
            continue;
        }
        let mut made = mean(samples);
        if let Some(shows) = fold.shows {
            let share = [channel(p, shows), channel(q, shows), channel(r, shows), channel(s, shows)];
            let share = [_mm256_cvtepi32_ps(share[0]), _mm256_cvtepi32_ps(share[1]), _mm256_cvtepi32_ps(share[2]), _mm256_cvtepi32_ps(share[3])];
            let weight = added(share);
            let some = _mm256_cmp_ps::<_CMP_GT_OQ>(weight, _mm256_setzero_ps());
            for (c, rule) in rules.iter().enumerate() {
                let linear = fold.linear[c];
                if !linear && *rule != Rule::Average {
                    continue;
                }
                let (mut plain, mut shown) = (_mm256_setzero_ps(), _mm256_setzero_ps());
                for at in 0..4 {
                    let bytes = channel(samples[at], c);
                    let value = if linear { light.read(bytes) } else { _mm256_cvtepi32_ps(bytes) };
                    plain = _mm256_add_ps(plain, value);
                    shown = _mm256_add_ps(shown, _mm256_mul_ps(value, share[at]));
                }
                let value = _mm256_blendv_ps(_mm256_div_ps(plain, _mm256_set1_ps(4.0)), _mm256_div_ps(shown, weight), some);
                let bytes = if linear { light.byte(value) } else { _mm256_cvttps_epi32(_mm256_add_ps(value, _mm256_set1_ps(0.5))) };
                made = put(made, bytes, c);
            }
        } else {
            for c in (0..4).filter(|&c| fold.linear[c]) {
                let mut sum = _mm256_setzero_ps();
                for sample in samples {
                    sum = _mm256_add_ps(sum, light.read(channel(sample, c)));
                }
                made = put(made, light.byte(_mm256_div_ps(sum, _mm256_set1_ps(4.0))), c);
            }
        }
        if major != 0 {
            made = _mm256_blendv_epi8(made, most(samples), _mm256_set1_epi32(major as i32));
        }
        if let Some((a, b)) = fold.normals {
            made = _mm256_andnot_si256(_mm256_set1_epi32(dropped as i32), made);
            let (x, y) = turned(samples, a, b);
            made = put(put(made, x, a), y, b);
        }
        store(out, made);
    }
    count
}

// The first and the second texel of each of eight pairs.
#[inline]
#[target_feature(enable = "avx2")]
fn apart(pairs: &[[u8; 8]; 8]) -> (__m256i, __m256i) {
    let halves = pairs.as_flattened().as_chunks::<32>().0;
    let (a, b) = (_mm256_castsi256_ps(loaded_wide(&halves[0])), _mm256_castsi256_ps(loaded_wide(&halves[1])));
    (_mm256_castps_si256(_mm256_shuffle_ps::<0x88>(a, b)), _mm256_castps_si256(_mm256_shuffle_ps::<0xdd>(a, b)))
}

// The two halves of `made` hold the pairs of the two halves each register of `apart` was loaded from.
#[inline]
#[target_feature(enable = "avx2")]
fn store(out: &mut [[u8; 4]; 8], made: __m256i) {
    stored_wide(&mut out.as_flattened_mut().as_chunks_mut::<32>().0[0], _mm256_permute4x64_epi64::<0xd8>(made));
}

#[inline]
#[target_feature(enable = "avx2")]
fn mean([p, q, r, s]: [__m256i; 4]) -> __m256i {
    let (low, two) = (_mm256_set1_epi16(0xff), _mm256_set1_epi16(2));
    let sum = |a: __m256i, b: __m256i, c: __m256i, d: __m256i| _mm256_srli_epi16::<2>(_mm256_add_epi16(_mm256_add_epi16(_mm256_add_epi16(a, b), _mm256_add_epi16(c, d)), two));
    let even = sum(_mm256_and_si256(p, low), _mm256_and_si256(q, low), _mm256_and_si256(r, low), _mm256_and_si256(s, low));
    let odd = sum(_mm256_srli_epi16::<8>(p), _mm256_srli_epi16::<8>(q), _mm256_srli_epi16::<8>(r), _mm256_srli_epi16::<8>(s));
    _mm256_or_si256(even, _mm256_slli_epi16::<8>(odd))
}

#[inline]
#[target_feature(enable = "avx2")]
fn channel(texels: __m256i, c: usize) -> __m256i {
    _mm256_and_si256(_mm256_srl_epi32(texels, _mm_cvtsi32_si128(8 * c as i32)), _mm256_set1_epi32(0xff))
}

#[inline]
#[target_feature(enable = "avx2")]
fn put(texels: __m256i, bytes: __m256i, c: usize) -> __m256i {
    let at = _mm_cvtsi32_si128(8 * c as i32);
    _mm256_or_si256(_mm256_andnot_si256(_mm256_sll_epi32(_mm256_set1_epi32(0xff), at), texels), _mm256_sll_epi32(bytes, at))
}

#[inline]
#[target_feature(enable = "avx2")]
fn added([a, b, c, d]: [__m256; 4]) -> __m256 {
    _mm256_add_ps(_mm256_add_ps(_mm256_add_ps(a, b), c), d)
}

// Eight plain reads follow, not a `gather`, which is faster on a fast core and slower than no kernel at all on an
// efficiency core of the same processor.
#[inline]
#[target_feature(enable = "avx2")]
fn places(at: __m256i) -> [usize; 8] {
    let pair = |two: i64| [two as u32 as usize, (two as u64 >> 32) as usize];
    let ([a, b], [c, d]) = (pair(_mm256_extract_epi64::<0>(at)), pair(_mm256_extract_epi64::<1>(at)));
    let ([e, f], [g, h]) = (pair(_mm256_extract_epi64::<2>(at)), pair(_mm256_extract_epi64::<3>(at)));
    [a, b, c, d, e, f, g, h]
}

struct Light<'a> {
    light: &'a [f32; 256],
    encoder: Encoder,
}

impl Light<'_> {
    #[inline]
    #[target_feature(enable = "avx2")]
    fn read(&self, bytes: __m256i) -> __m256 {
        let [a, b, c, d, e, f, g, h] = places(bytes).map(|at| self.light[at & 0xff]);
        _mm256_setr_ps(a, b, c, d, e, f, g, h)
    }

    // `Encoder::byte`.
    #[inline]
    #[target_feature(enable = "avx2")]
    fn byte(&self, value: __m256) -> __m256i {
        let place = _mm256_mul_ps(value, _mm256_set1_ps(ROWS as f32));
        let row = _mm256_min_epi32(_mm256_cvttps_epi32(place), _mm256_set1_epi32(ROWS as i32 - 1));
        let along = _mm256_cvttps_epi32(_mm256_mul_ps(_mm256_sub_ps(place, _mm256_cvtepi32_ps(row)), _mm256_set1_ps(PARTS as f32)));
        let along = _mm256_min_epi32(along, _mm256_set1_epi32(PARTS as i32 - 1));
        let [a, b, c, d, e, f, g, h] = places(row).map(|at| self.encoder.rows[at & (ROWS - 1)] as i32);
        _mm256_srli_epi32::<24>(_mm256_add_epi32(_mm256_setr_epi32(a, b, c, d, e, f, g, h), along))
    }
}

#[inline]
#[target_feature(enable = "avx2")]
fn most([p, q, r, s]: [__m256i; 4]) -> __m256i {
    let same = |a: __m256i, b: __m256i| _mm256_cmpeq_epi8(a, b);
    let later = _mm256_blendv_epi8(_mm256_blendv_epi8(p, r, same(r, s)), q, _mm256_or_si256(same(q, r), same(q, s)));
    _mm256_blendv_epi8(later, p, _mm256_or_si256(_mm256_or_si256(same(p, q), same(p, r)), same(p, s)))
}

#[inline]
#[target_feature(enable = "avx2")]
fn turned(samples: [__m256i; 4], a: usize, b: usize) -> (__m256i, __m256i) {
    let (one, zero) = (_mm256_set1_ps(1.0), _mm256_setzero_ps());
    let axis = |bytes: __m256i| _mm256_sub_ps(_mm256_mul_ps(_mm256_div_ps(_mm256_cvtepi32_ps(bytes), _mm256_set1_ps(255.0)), _mm256_set1_ps(2.0)), one);
    let (mut x, mut y, mut z) = (zero, zero, zero);
    for sample in samples {
        let (along, up) = (axis(channel(sample, a)), axis(channel(sample, b)));
        let left = _mm256_sub_ps(_mm256_sub_ps(one, _mm256_mul_ps(along, along)), _mm256_mul_ps(up, up));
        (x, y, z) = (_mm256_add_ps(x, along), _mm256_add_ps(y, up), _mm256_add_ps(z, _mm256_sqrt_ps(_mm256_max_ps(left, zero))));
    }
    let squared = _mm256_add_ps(_mm256_add_ps(_mm256_mul_ps(x, x), _mm256_mul_ps(y, y)), _mm256_mul_ps(z, z));
    let length = _mm256_sqrt_ps(squared);
    let none = _mm256_castps_si256(_mm256_cmp_ps::<_CMP_EQ_OQ>(length, zero));
    let unit = |v: __m256| {
        let value = _mm256_mul_ps(_mm256_mul_ps(_mm256_add_ps(_mm256_div_ps(v, length), one), _mm256_set1_ps(0.5)), _mm256_set1_ps(255.0));
        let value = _mm256_min_ps(_mm256_max_ps(_mm256_add_ps(value, _mm256_set1_ps(0.5)), zero), _mm256_set1_ps(255.0));
        _mm256_blendv_epi8(_mm256_cvttps_epi32(value), _mm256_set1_epi32(128), none)
    };
    (unit(x), unit(y))
}
