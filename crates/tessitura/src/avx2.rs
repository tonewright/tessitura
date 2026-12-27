// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(unsafe_code)]

//! What every kernel here is made of: registers read and written, and packed indices spread one to a byte.

use std::arch::x86_64::*;

/// Whether the processor has all that the kernels ask for.
pub(crate) fn had() -> bool {
    std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("f16c")
}

/// The four lines of a row of blocks, sixteen bytes a block.
pub(crate) fn lines(out: &mut [u8], pitch: usize) -> [&mut [[u8; 16]]; 4] {
    let (first, rest) = out.split_at_mut(pitch);
    let (second, rest) = rest.split_at_mut(pitch);
    let (third, fourth) = rest.split_at_mut(pitch);
    [first, second, third, fourth].map(|line| line.as_chunks_mut::<16>().0)
}

// `pdep` would spread the indices in one step, and takes hundreds of cycles on an AMD processor before Zen 3.
/// Sixteen indices of `wide` bits each, one to a byte.
#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn spread(indices: u64, wide: u32) -> __m128i {
    let step = wide as i32;
    let shifts = _mm256_mullo_epi32(_mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7), _mm256_set1_epi32(step));
    let eight = |bits: u64| _mm256_and_si256(_mm256_srlv_epi32(_mm256_set1_epi32(bits as i32), shifts), _mm256_set1_epi32((1 << step) - 1));
    let words = _mm256_packus_epi32(eight(indices), eight(indices >> (8 * wide)));
    let bytes = _mm256_packus_epi16(words, words);
    _mm_unpacklo_epi32(_mm256_castsi256_si128(bytes), _mm256_extracti128_si256::<1>(bytes))
}

/// `indices` with a zero bit put in at bit `at`, where one index is stored a bit short.
#[inline(always)]
pub(crate) fn with_gap(indices: u64, at: u32) -> u64 {
    let below = (1u64 << at) - 1;
    indices & below | (indices & !below) << 1
}

#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn loaded(from: &[u8; 16]) -> __m128i {
    // SAFETY: an array of sixteen bytes is read whole, at any alignment.
    unsafe { _mm_loadu_si128(from.as_ptr().cast()) }
}

#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn eight(from: &[i32; 8]) -> __m256i {
    // SAFETY: an array of thirty-two bytes is read whole, at any alignment.
    unsafe { _mm256_loadu_si256(from.as_ptr().cast()) }
}

#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn stored(to: &mut [u8; 16], texels: __m128i) {
    // SAFETY: an array of sixteen bytes is written whole, at any alignment.
    unsafe { _mm_storeu_si128(to.as_mut_ptr().cast(), texels) }
}

#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn loaded_wide(from: &[u8; 32]) -> __m256i {
    // SAFETY: an array of thirty-two bytes is read whole, at any alignment.
    unsafe { _mm256_loadu_si256(from.as_ptr().cast()) }
}

#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn stored_wide(to: &mut [u8; 32], texels: __m256i) {
    // SAFETY: an array of thirty-two bytes is written whole, at any alignment.
    unsafe { _mm256_storeu_si256(to.as_mut_ptr().cast(), texels) }
}

/// Eight half floats as bytes, one to a lane of 32 bits: clamped to zero and one, and rounded.
#[inline]
#[target_feature(enable = "avx2,f16c")]
pub(crate) fn bytes_of(halves: __m128i) -> __m256i {
    rounded(_mm256_cvtph_ps(halves))
}

/// Eight floats as bytes, one to a lane of 32 bits: clamped to zero and one, and rounded.
#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn rounded(floats: __m256) -> __m256i {
    // The order of the operands makes a value that is no number zero.
    let clamped = _mm256_min_ps(_mm256_max_ps(floats, _mm256_setzero_ps()), _mm256_set1_ps(1.0));
    _mm256_cvttps_epi32(_mm256_add_ps(_mm256_mul_ps(clamped, _mm256_set1_ps(255.0)), _mm256_set1_ps(0.5)))
}
