// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::arch::x86_64::*;

use crate::avx2::{bytes_of, loaded, stored};

#[target_feature(enable = "avx2,f16c")]
pub(super) fn halves(from: &[[u8; 8]], to: &mut [[u8; 4]]) {
    let ((fours, rest), (out, rest_out)) = (from.as_chunks::<4>(), to.as_chunks_mut::<4>());
    for (from, to) in fours.iter().zip(out) {
        let (low, high) = from.as_flattened().split_at(16);
        let two = |of: &[u8]| bytes_of(loaded(of.first_chunk().expect("two texels are sixteen bytes")));
        let words = _mm256_packs_epi32(two(low), two(high));
        let bytes = _mm256_packus_epi16(words, words);
        // Each half of the register holds a texel of the first pair and one of the second.
        let texels = _mm_unpacklo_epi32(_mm256_castsi256_si128(bytes), _mm256_extracti128_si256::<1>(bytes));
        stored(to.as_flattened_mut().first_chunk_mut().expect("four texels are sixteen bytes"), texels);
    }
    rest_out.iter_mut().zip(rest).for_each(|(to, from)| *to = crate::Format::Rgba16f.texel(from));
}

#[target_feature(enable = "avx2,f16c")]
pub(super) fn packed(from: &[[u8; 4]], to: &mut [[u8; 4]]) {
    let ((eights, rest), (out, rest_out)) = (from.as_chunks::<8>(), to.as_chunks_mut::<8>());
    for (from, to) in eights.iter().zip(out) {
        let (low, high) = from.as_flattened().split_at(16);
        let four = |of: &[u8]| loaded(of.first_chunk().expect("four texels are sixteen bytes"));
        let texels = _mm256_set_m128i(four(high), four(low));
        // Each a half float's exponent and the top of its mantissa.
        let eleven = _mm256_set1_epi32(0x7ff0);
        let red = _mm256_and_si256(_mm256_slli_epi32::<4>(texels), eleven);
        let green = _mm256_and_si256(_mm256_srli_epi32::<7>(texels), eleven);
        let blue = _mm256_slli_epi32::<5>(_mm256_srli_epi32::<22>(texels));
        let byte = |halves: __m256i| bytes_of(_mm_packus_epi32(_mm256_castsi256_si128(halves), _mm256_extracti128_si256::<1>(halves)));
        let pair = _mm256_or_si256(byte(red), _mm256_slli_epi32::<8>(byte(green)));
        let whole = _mm256_or_si256(pair, _mm256_or_si256(_mm256_slli_epi32::<16>(byte(blue)), _mm256_set1_epi32(0xff << 24)));
        let (first, second) = to.as_flattened_mut().split_at_mut(16);
        stored(first.first_chunk_mut().expect("four texels are sixteen bytes"), _mm256_castsi256_si128(whole));
        stored(second.first_chunk_mut().expect("four texels are sixteen bytes"), _mm256_extracti128_si256::<1>(whole));
    }
    rest_out.iter_mut().zip(rest).for_each(|(to, from)| *to = super::unpacked(u32::from_le_bytes(*from)));
}
