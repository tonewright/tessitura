// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::arch::x86_64::*;

use crate::avx2::{eight, lines, loaded, rounded, spread, stored};

const OPAQUE: i32 = 0xff << 24;

/// BC1's blocks.
#[target_feature(enable = "avx2")]
pub(super) fn colour(blocks: &[[u8; 8]], out: &mut [u8], pitch: usize) {
    let mut lines = lines(out, pitch);
    for (from, eight) in (0..).step_by(8).zip(blocks.chunks(8)) {
        let mut colours = [0u64; 8];
        colours.iter_mut().zip(eight).for_each(|(to, block)| *to = u64::from_le_bytes(*block));
        let palettes = palettes::<false>(&colours);
        for (at, (colours, palette)) in colours.iter().zip(palettes).take(eight.len()).enumerate() {
            for (line, texels) in lines.iter_mut().zip(placed(palette, *colours)) {
                stored(&mut line[from + at], texels);
            }
        }
    }
}

/// BC2's blocks, or BC3's where `SMOOTH`.
#[target_feature(enable = "avx2")]
pub(super) fn colour_and_alpha<const SMOOTH: bool>(blocks: &[[u8; 16]], out: &mut [u8], pitch: usize) {
    let mut lines = lines(out, pitch);
    for (from, eight) in (0..).step_by(8).zip(blocks.chunks(8)) {
        let (mut alphas, mut colours) = ([0u64; 8], [0u64; 8]);
        for (block, (alpha, colour)) in eight.iter().zip(alphas.iter_mut().zip(&mut colours)) {
            let bits = u128::from_le_bytes(*block);
            (*alpha, *colour) = (bits as u64, (bits >> 64) as u64);
        }
        let palettes = palettes::<true>(&colours);
        for (at, ((colours, palette), alpha)) in colours.iter().zip(palettes).zip(alphas).take(eight.len()).enumerate() {
            let alpha = if SMOOTH { smooth::<1, 1>(alpha) } else { sharp(alpha) };
            let shown = [placed_in::<3>(alpha, 0), placed_in::<3>(alpha, 1), placed_in::<3>(alpha, 2), placed_in::<3>(alpha, 3)];
            for ((line, texels), alpha) in lines.iter_mut().zip(placed(palette, *colours)).zip(shown) {
                stored(&mut line[from + at], _mm_or_si128(texels, alpha));
            }
        }
    }
}

/// BC4's blocks, or its signed kin's.
#[target_feature(enable = "avx2")]
pub(super) fn red<const SIGNED: bool>(blocks: &[[u8; 8]], out: &mut [u8], pitch: usize) {
    let mut lines = lines(out, pitch);
    for (at, block) in blocks.iter().enumerate() {
        let bits = u64::from_le_bytes(*block);
        let red = if SIGNED { signed(bits) } else { smooth::<3, 2>(bits) };
        for (row, line) in lines.iter_mut().enumerate() {
            stored(&mut line[at], _mm_or_si128(placed_in::<0>(red, row), _mm_set1_epi32(OPAQUE)));
        }
    }
}

/// BC5's blocks, or its signed kin's.
#[target_feature(enable = "avx2")]
pub(super) fn red_and_green<const SIGNED: bool>(blocks: &[[u8; 16]], out: &mut [u8], pitch: usize) {
    let mut lines = lines(out, pitch);
    for (at, block) in blocks.iter().enumerate() {
        let bits = u128::from_le_bytes(*block);
        let (red, green) = (bits as u64, (bits >> 64) as u64);
        let (red, green) = if SIGNED { (signed(red), signed(green)) } else { (smooth::<3, 2>(red), smooth::<3, 2>(green)) };
        for (row, line) in lines.iter_mut().enumerate() {
            let pair = _mm_or_si128(placed_in::<0>(red, row), placed_in::<1>(green, row));
            stored(&mut line[at], _mm_or_si128(pair, _mm_set1_epi32(OPAQUE)));
        }
    }
}

// The four colours of eight blocks at once, by the plain decoder's own fixed-point sums. BC2 and BC3 have no clear
// colour, and leave their alpha for the block's own.
#[inline]
#[target_feature(enable = "avx2")]
fn palettes<const ALPHA_APART: bool>(colours: &[u64; 8]) -> [__m128i; 8] {
    let ends = eight(&std::array::from_fn(|at| colours[at] as i32));
    let (first, second) = (_mm256_and_si256(ends, _mm256_set1_epi32(0xffff)), _mm256_srli_epi32::<16>(ends));
    let apart = |end: __m256i| {
        let five = _mm256_set1_epi32(31);
        [_mm256_srli_epi32::<11>(end), _mm256_and_si256(_mm256_srli_epi32::<5>(end), _mm256_set1_epi32(63)), _mm256_and_si256(end, five)]
    };
    let ([r0, g0, b0], [r1, g1, b1]) = (apart(first), apart(second));
    let scaled = |v: __m256i, by: i32, more: i32| _mm256_add_epi32(_mm256_mullo_epi32(v, _mm256_set1_epi32(by)), _mm256_set1_epi32(more));
    let alpha = _mm256_set1_epi32(if ALPHA_APART { 0 } else { OPAQUE });
    let packed = |r: __m256i, g: __m256i, b: __m256i| {
        _mm256_or_si256(_mm256_or_si256(r, _mm256_slli_epi32::<8>(g)), _mm256_or_si256(_mm256_slli_epi32::<16>(b), alpha))
    };
    let end = |r: __m256i, g: __m256i, b: __m256i| {
        packed(_mm256_srli_epi32::<6>(scaled(r, 527, 23)), _mm256_srli_epi32::<6>(scaled(g, 259, 33)), _mm256_srli_epi32::<6>(scaled(b, 527, 23)))
    };
    let third = |near: __m256i, far: __m256i, by: i32, more: i32| scaled(_mm256_add_epi32(_mm256_add_epi32(near, near), far), by, more);
    let between = |near: [__m256i; 3], far: [__m256i; 3]| {
        packed(
            _mm256_srli_epi32::<7>(third(near[0], far[0], 351, 61)),
            _mm256_srli_epi32::<11>(third(near[1], far[1], 2763, 1039)),
            _mm256_srli_epi32::<7>(third(near[2], far[2], 351, 61)),
        )
    };
    let (mut third_from_first, mut third_from_second) = (between([r0, g0, b0], [r1, g1, b1]), between([r1, g1, b1], [r0, g0, b0]));
    if !ALPHA_APART {
        let half = packed(
            _mm256_srli_epi32::<8>(scaled(_mm256_add_epi32(r0, r1), 1053, 125)),
            _mm256_srli_epi32::<11>(scaled(_mm256_add_epi32(g0, g1), 4145, 1019)),
            _mm256_srli_epi32::<8>(scaled(_mm256_add_epi32(b0, b1), 1053, 125)),
        );
        let thirds = _mm256_cmpgt_epi32(first, second);
        third_from_first = _mm256_blendv_epi8(half, third_from_first, thirds);
        third_from_second = _mm256_and_si256(third_from_second, thirds);
    }
    let (first, second) = (end(r0, g0, b0), end(r1, g1, b1));
    let (low, high) = (_mm256_unpacklo_epi32(first, second), _mm256_unpackhi_epi32(first, second));
    let (low_thirds, high_thirds) = (_mm256_unpacklo_epi32(third_from_first, third_from_second), _mm256_unpackhi_epi32(third_from_first, third_from_second));
    let a = _mm256_unpacklo_epi64(low, low_thirds);
    let b = _mm256_unpackhi_epi64(low, low_thirds);
    let c = _mm256_unpacklo_epi64(high, high_thirds);
    let d = _mm256_unpackhi_epi64(high, high_thirds);
    [
        _mm256_castsi256_si128(a),
        _mm256_castsi256_si128(b),
        _mm256_castsi256_si128(c),
        _mm256_castsi256_si128(d),
        _mm256_extracti128_si256::<1>(a),
        _mm256_extracti128_si256::<1>(b),
        _mm256_extracti128_si256::<1>(c),
        _mm256_extracti128_si256::<1>(d),
    ]
}

// Where a line's four texels lie in a palette of four colours, by the byte of its indices.
static PLACES: [[u8; 16]; 256] = {
    let mut out = [[0; 16]; 256];
    let mut at = 0;
    while at < 256 * 16 {
        out[at / 16][at % 16] = (((at / 16) >> (at % 16 / 4 * 2)) & 3) as u8 * 4 + (at % 4) as u8;
        at += 1;
    }
    out
};

#[inline]
#[target_feature(enable = "avx2")]
fn placed(palette: __m128i, colours: u64) -> [__m128i; 4] {
    let line = |at: u32| _mm_shuffle_epi8(palette, loaded(&PLACES[usize::from((colours >> (32 + 8 * at)) as u8)]));
    [line(0), line(1), line(2), line(3)]
}

const fn channel(channel: usize) -> [[u8; 16]; 4] {
    let mut out = [[0x80; 16]; 4];
    let mut at = 0;
    while at < 16 {
        out[at / 4][at % 4 * 4 + channel] = at as u8;
        at += 1;
    }
    out
}

// A line of sixteen bytes, one a texel, each in its texel's channel `C`.
#[inline]
#[target_feature(enable = "avx2")]
fn placed_in<const C: usize>(bytes: __m128i, line: usize) -> __m128i {
    _mm_shuffle_epi8(bytes, loaded(const { &channel(C) }[line].first_chunk().expect("a line is sixteen bytes")))
}

#[inline]
#[target_feature(enable = "avx2")]
fn sharp(alpha: u64) -> __m128i {
    let pairs = _mm_cvtsi64_si128(alpha as i64);
    let low = _mm_set1_epi8(15);
    let four = _mm_unpacklo_epi8(_mm_and_si128(pairs, low), _mm_and_si128(_mm_srli_epi16::<4>(pairs), low));
    _mm_or_si128(four, _mm_slli_epi16::<4>(four))
}

// Eight values between two ends, sevenths or, where the first is not the larger, fifths, a nought and a full one; `SEVENTHS`
// and `FIFTHS` are what is added before dividing, as BC3's alpha is cut and BC4's red rounded.
#[inline]
#[target_feature(enable = "avx2")]
fn smooth<const SEVENTHS: i16, const FIFTHS: i16>(block: u64) -> __m128i {
    let (first, second) = (block as u8, (block >> 8) as u8);
    let (first_end, second_end) = (_mm_set1_epi16(i16::from(first)), _mm_set1_epi16(i16::from(second)));
    let mixed = |of_first: __m128i, of_second: __m128i, more: i16, by: i16| {
        let sum = _mm_add_epi16(_mm_mullo_epi16(first_end, of_first), _mm_mullo_epi16(second_end, of_second));
        _mm_mulhi_epu16(_mm_add_epi16(sum, _mm_set1_epi16(more)), _mm_set1_epi16(by))
    };
    let values = if first > second {
        mixed(_mm_setr_epi16(7, 0, 6, 5, 4, 3, 2, 1), _mm_setr_epi16(0, 7, 1, 2, 3, 4, 5, 6), SEVENTHS, 9363)
    } else {
        _mm_or_si128(mixed(_mm_setr_epi16(5, 0, 4, 3, 2, 1, 0, 0), _mm_setr_epi16(0, 5, 1, 2, 3, 4, 0, 0), FIFTHS, 13108), _mm_setr_epi16(0, 0, 0, 0, 0, 0, 0, 255))
    };
    _mm_shuffle_epi8(_mm_packus_epi16(values, values), spread(block >> 16, 3))
}

// The same between ends from minus one to one, clamped to zero and one, by the plain decoder's own sums of floats.
#[inline]
#[target_feature(enable = "avx2")]
fn signed(block: u64) -> __m128i {
    let end = |byte: u8| (f32::from(byte as i8) / 127.0).max(-1.0);
    let (first, second) = (end(block as u8), end((block >> 8) as u8));
    let mixed = |of_first: __m256, of_second: __m256, parts: f32| {
        let sum = _mm256_add_ps(_mm256_mul_ps(of_first, _mm256_set1_ps(first)), _mm256_mul_ps(of_second, _mm256_set1_ps(second)));
        _mm256_div_ps(sum, _mm256_set1_ps(parts))
    };
    let between = if first > second {
        mixed(_mm256_setr_ps(0.0, 0.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0), _mm256_setr_ps(0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0), 7.0)
    } else {
        _mm256_blend_ps::<0x80>(mixed(_mm256_setr_ps(0.0, 0.0, 4.0, 3.0, 2.0, 1.0, 0.0, 0.0), _mm256_setr_ps(0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 0.0, 0.0), 5.0), _mm256_set1_ps(1.0))
    };
    let values = _mm256_blend_ps::<3>(between, _mm256_setr_ps(first, second, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
    let bytes = rounded(values);
    let words = _mm_packus_epi32(_mm256_castsi256_si128(bytes), _mm256_extracti128_si256::<1>(bytes));
    _mm_shuffle_epi8(_mm_packus_epi16(words, words), spread(block >> 16, 3))
}
