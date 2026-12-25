// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(unsafe_code)]

use std::arch::x86_64::*;

use super::shapes::{FOUR_BITS, HALVES, SHORT_OF_HALVES, SHORT_OF_THIRDS, THIRDS, THREE_BITS, TWO_BITS};

struct Mode {
    subsets: usize,
    shape: u32,
    rotation: u32,
    selector: u32,
    colour: u32,
    alpha: u32,
    low_bit_an_end: bool,
    low_bit_a_subset: bool,
    index: u32,
    second: u32,
}

const fn mode([subsets, shape, rotation, selector]: [u32; 4], [colour, alpha]: [u32; 2], [end, subset]: [u32; 2], [index, second]: [u32; 2]) -> Mode {
    Mode { subsets: subsets as usize, shape, rotation, selector, colour, alpha, low_bit_an_end: end == 1, low_bit_a_subset: subset == 1, index, second }
}

const MODES: [Mode; 8] = [
    mode([3, 4, 0, 0], [4, 0], [1, 0], [3, 0]),
    mode([2, 6, 0, 0], [6, 0], [0, 1], [3, 0]),
    mode([3, 6, 0, 0], [5, 0], [0, 0], [2, 0]),
    mode([2, 6, 0, 0], [7, 0], [1, 0], [2, 0]),
    mode([1, 0, 2, 1], [5, 6], [0, 0], [2, 3]),
    mode([1, 0, 2, 0], [7, 8], [0, 0], [2, 2]),
    mode([1, 0, 0, 0], [7, 7], [1, 0], [4, 0]),
    mode([2, 6, 0, 0], [5, 5], [1, 0], [2, 0]),
];

const WEIGHTS: [[u8; 16]; 5] = [[0; 16], [0; 16], padded(TWO_BITS), padded(THREE_BITS), FOUR_BITS];

const fn padded<const N: usize>(weights: [u8; N]) -> [u8; 16] {
    let mut out = [0; 16];
    let mut at = 0;
    while at < N {
        out[at] = weights[at];
        at += 1;
    }
    out
}

const TURNED: [i32; 4] = [0x0302_0100, 0x0002_0103, 0x0102_0300, 0x0203_0100];

// No closure holding a vector register goes to a function of `core`'s, as `map`: compiled without AVX2, that could not
// inline it, and each call would pass its registers through memory.
#[target_feature(enable = "avx2")]
pub(super) fn row(blocks: &[[u8; 16]], out: &mut [u8], pitch: usize) {
    let (first, rest) = out.split_at_mut(pitch);
    let (second, rest) = rest.split_at_mut(pitch);
    let (third, fourth) = rest.split_at_mut(pitch);
    let [first, second, third, fourth] = [first, second, third, fourth].map(|line| line.as_chunks_mut::<16>().0);
    assert!([first.len(), second.len(), third.len(), fourth.len()].iter().all(|room| *room >= blocks.len()));
    for ((((block, a), b), c), d) in blocks.iter().zip(first).zip(second).zip(third).zip(fourth) {
        let bits = u128::from_le_bytes(*block);
        let (top, low) = match block[0].trailing_zeros() {
            0 => decoded::<0>(bits),
            1 => decoded::<1>(bits),
            2 => decoded::<2>(bits),
            3 => decoded::<3>(bits),
            4 => decoded::<4>(bits),
            5 => decoded::<5>(bits),
            6 => decoded::<6>(bits),
            7 => decoded::<7>(bits),
            _ => (_mm256_setzero_si256(), _mm256_setzero_si256()),
        };
        stored(a, _mm256_castsi256_si128(top));
        stored(b, _mm256_extracti128_si256::<1>(top));
        stored(c, _mm256_castsi256_si128(low));
        stored(d, _mm256_extracti128_si256::<1>(low));
    }
}

#[inline]
#[target_feature(enable = "avx2")]
fn decoded<const M: usize>(block: u128) -> (__m256i, __m256i) {
    let Mode { subsets, rotation, selector, index, second, .. } = const { &MODES[M] };
    let mut bits = Bits(block >> (M + 1));
    let shape = bits.take(MODES[M].shape) as usize;
    let turned = bits.take(*rotation) as usize;
    let swapped = bits.take(*selector) == 1;
    let ends = ends::<M>(&mut bits);

    let mut indices = with_gap(bits.0 as u64, index - 1);
    match subsets {
        2 => indices = with_gap(indices, u32::from(SHORT_OF_HALVES[shape]) * index + index - 1),
        3 => {
            let [first, second] = SHORT_OF_THIRDS[shape];
            indices = with_gap(indices, u32::from(first) * index + index - 1);
            indices = with_gap(indices, u32::from(second) * index + index - 1);
        }
        _ => {}
    }
    let mut colour = weights(indices, *index);
    let mut alpha = colour;
    if *second > 0 {
        alpha = weights(with_gap((bits.0 >> (16 * index - 1)) as u64, second - 1), *second);
        if swapped {
            std::mem::swap(&mut colour, &mut alpha);
        }
    }

    let (colour, alpha) = (paired(colour), paired(alpha));
    let subset_of: &[u8; 16] = if *subsets == 3 { &THIRDS[shape] } else { &HALVES[shape] };
    let ends_at = |at: usize| match subsets {
        1 => _mm256_set1_epi64x(ends[0]),
        _ => {
            let of = |at: usize| ends[usize::from(subset_of[at]) % 3];
            _mm256_setr_epi64x(of(at), of(at + 1), of(at + 4), of(at + 5))
        }
    };
    let mixed = |half: usize, at: usize, places: __m256i| {
        let mut shares = _mm256_shuffle_epi8(colour[half], places);
        if *second > 0 {
            shares = _mm256_blend_epi16::<0x88>(shares, _mm256_shuffle_epi8(alpha[half], places));
        }
        _mm256_srli_epi16::<6>(_mm256_add_epi16(_mm256_maddubs_epi16(ends_at(at), shares), _mm256_set1_epi16(32)))
    };
    let (left, right) = (places([0, 1, 4, 5]), places([2, 3, 6, 7]));
    let top = _mm256_packus_epi16(mixed(0, 0, left), mixed(0, 2, right));
    let low = _mm256_packus_epi16(mixed(1, 8, left), mixed(1, 10, right));
    if *rotation == 0 || turned == 0 {
        return (top, low);
    }
    let texel_at = _mm256_setr_epi32(0, 0x0404_0404, 0x0808_0808, 0x0c0c_0c0c, 0, 0x0404_0404, 0x0808_0808, 0x0c0c_0c0c);
    let back = _mm256_add_epi32(_mm256_set1_epi32(TURNED[turned]), texel_at);
    (_mm256_shuffle_epi8(top, back), _mm256_shuffle_epi8(low, back))
}

struct Bits(u128);

impl Bits {
    #[inline(always)]
    fn take(&mut self, count: u32) -> u32 {
        let taken = self.0 as u32 & ((1 << count) - 1);
        self.0 >>= count;
        taken
    }
}

#[inline(always)]
fn ends<const M: usize>(bits: &mut Bits) -> [i64; 3] {
    let mode = const { &MODES[M] };
    let count = mode.subsets * 2;
    let mut ends = [[0u32; 6]; 4];
    for (c, channel) in ends.iter_mut().enumerate() {
        let wide = if c == 3 { mode.alpha } else { mode.colour };
        if wide > 0 {
            channel[..count].iter_mut().for_each(|end| *end = bits.take(wide));
        }
    }
    let lengthened = mode.low_bit_an_end || mode.low_bit_a_subset;
    if lengthened {
        let mut low = [0u32; 6];
        if mode.low_bit_an_end {
            low[..count].iter_mut().for_each(|bit| *bit = bits.take(1));
        } else {
            low[..count].as_chunks_mut::<2>().0.iter_mut().for_each(|pair| *pair = [bits.take(1); 2]);
        }
        ends.iter_mut().for_each(|channel| channel.iter_mut().zip(low).for_each(|(end, bit)| *end = *end << 1 | bit));
    }
    std::array::from_fn(|subset| {
        if subset >= mode.subsets {
            return 0;
        }
        (0..4).fold(0, |packed, c| {
            let stored = if c == 3 { mode.alpha } else { mode.colour };
            let wide = stored + u32::from(lengthened);
            let byte = |end: u32| match stored {
                0 => 255,
                _ => (end << (8 - wide)) | (end << (8 - wide) >> wide),
            };
            packed | i64::from(byte(ends[c][subset * 2]) | byte(ends[c][subset * 2 + 1]) << 8) << (16 * c)
        })
    })
}

#[inline(always)]
fn with_gap(indices: u64, at: u32) -> u64 {
    let below = (1u64 << at) - 1;
    indices & below | (indices & !below) << 1
}

// `pdep` would spread the indices in one step, and takes hundreds of cycles on an AMD processor before Zen 3.
#[inline]
#[target_feature(enable = "avx2")]
fn weights(indices: u64, wide: u32) -> __m128i {
    let step = wide as i32;
    let shifts = _mm256_mullo_epi32(_mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7), _mm256_set1_epi32(step));
    let eight = |bits: u64| _mm256_and_si256(_mm256_srlv_epi32(_mm256_set1_epi32(bits as i32), shifts), _mm256_set1_epi32((1 << step) - 1));
    let words = _mm256_packus_epi32(eight(indices), eight(indices >> (8 * wide)));
    let bytes = _mm256_packus_epi16(words, words);
    let spread = _mm_unpacklo_epi32(_mm256_castsi256_si128(bytes), _mm256_extracti128_si256::<1>(bytes));
    _mm_shuffle_epi8(loaded(&WEIGHTS[wide as usize]), spread)
}

#[inline]
#[target_feature(enable = "avx2")]
fn paired(weights: __m128i) -> [__m256i; 2] {
    let rest = _mm_sub_epi8(_mm_set1_epi8(64), weights);
    [_mm256_broadcastsi128_si256(_mm_unpacklo_epi8(rest, weights)), _mm256_broadcastsi128_si256(_mm_unpackhi_epi8(rest, weights))]
}

#[inline]
#[target_feature(enable = "avx2")]
fn places(texels: [i64; 4]) -> __m256i {
    let of = |at: i64| (at * 2 + ((at * 2 + 1) << 8)) * 0x0001_0001_0001_0001;
    _mm256_setr_epi64x(of(texels[0]), of(texels[1]), of(texels[2]), of(texels[3]))
}

#[inline]
#[target_feature(enable = "avx2")]
fn loaded(from: &[u8; 16]) -> __m128i {
    // SAFETY: an array of sixteen bytes is read whole, at any alignment.
    unsafe { _mm_loadu_si128(from.as_ptr().cast()) }
}

#[inline]
#[target_feature(enable = "avx2")]
fn stored(to: &mut [u8; 16], texels: __m128i) {
    // SAFETY: an array of sixteen bytes is written whole, at any alignment.
    unsafe { _mm_storeu_si128(to.as_mut_ptr().cast(), texels) }
}
