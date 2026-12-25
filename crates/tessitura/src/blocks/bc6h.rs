// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod modes;

use std::arch::x86_64::*;

use modes::{Mode, MODES};
use crate::avx2::{bytes_of, eight, lines, loaded, spread, stored, with_gap};
use crate::bc7::shapes::{FOUR_BITS, HALVES, SHORT_OF_HALVES, THREE_BITS};

#[target_feature(enable = "avx2,f16c")]
pub(super) fn row(blocks: &[[u8; 16]], out: &mut [u8], pitch: usize) {
    let mut lines = lines(out, pitch);
    for (at, block) in blocks.iter().enumerate() {
        let bits = u128::from_le_bytes(*block);
        let texels = match block[0] & 31 {
            code if code & 3 == 0 => decoded::<0>(bits),
            code if code & 3 == 1 => decoded::<1>(bits),
            0b00010 => decoded::<2>(bits),
            0b00110 => decoded::<3>(bits),
            0b01010 => decoded::<4>(bits),
            0b01110 => decoded::<5>(bits),
            0b10010 => decoded::<6>(bits),
            0b10110 => decoded::<7>(bits),
            0b11010 => decoded::<8>(bits),
            0b11110 => decoded::<9>(bits),
            0b00011 => decoded::<10>(bits),
            0b00111 => decoded::<11>(bits),
            0b01011 => decoded::<12>(bits),
            0b01111 => decoded::<13>(bits),
            _ => [_mm_set1_epi32(0xff << 24); 4],
        };
        for (line, texels) in lines.iter_mut().zip(texels) {
            stored(&mut line[at], texels);
        }
    }
}

const FOURS: [[i32; 8]; 2] = [eighth(&FOUR_BITS, 0), eighth(&FOUR_BITS, 8)];
const THREES: [i32; 8] = eighth(&THREE_BITS, 0);

const fn eighth(weights: &[u8], from: usize) -> [i32; 8] {
    let mut out = [0; 8];
    let mut at = 0;
    while at < 8 {
        out[at] = weights[from + at] as i32;
        at += 1;
    }
    out
}

static SECOND_HALF: [[u8; 16]; 32] = {
    let mut out = [[0; 16]; 32];
    let mut at = 0;
    while at < 32 * 16 {
        out[at / 16][at % 16] = HALVES[at / 16][at % 16] * 8;
        at += 1;
    }
    out
};

#[inline]
#[target_feature(enable = "avx2,f16c")]
fn decoded<const M: usize>(block: u128) -> [__m128i; 4] {
    let (ends, rest) = ends::<M>(block);
    let halves = const { MODES[M].halves };
    let places = if halves {
        let shape = (rest & 31) as usize;
        let indices = with_gap(with_gap((rest >> 5) as u64, 2), u32::from(SHORT_OF_HALVES[shape]) * 3 + 2);
        _mm_or_si128(spread(indices, 3), loaded(&SECOND_HALF[shape]))
    } else {
        spread(with_gap(rest as u64, 3), 4)
    };
    let channel = |ends: [i32; 4]| {
        let (low, high) = if halves {
            (between(ends[0], ends[1], &THREES), between(ends[2], ends[3], &THREES))
        } else {
            (between(ends[0], ends[1], &FOURS[0]), between(ends[0], ends[1], &FOURS[1]))
        };
        _mm_shuffle_epi8(_mm_packus_epi16(low, high), places)
    };
    let (red, green, blue) = (channel(ends[0]), channel(ends[1]), channel(ends[2]));
    let (pairs, more) = (_mm_unpacklo_epi8(red, green), _mm_unpackhi_epi8(red, green));
    let (last, more_last) = (_mm_unpacklo_epi8(blue, _mm_set1_epi8(-1)), _mm_unpackhi_epi8(blue, _mm_set1_epi8(-1)));
    [_mm_unpacklo_epi16(pairs, last), _mm_unpackhi_epi16(pairs, last), _mm_unpacklo_epi16(more, more_last), _mm_unpackhi_epi16(more, more_last)]
}

// Eight values between two ends as half floats, each made the byte it decodes to.
#[inline]
#[target_feature(enable = "avx2,f16c")]
fn between(first: i32, second: i32, weights: &[i32; 8]) -> __m128i {
    let turned = _mm256_mullo_epi32(_mm256_set1_epi32(second - first), eight(weights));
    let mixed = _mm256_srai_epi32::<6>(_mm256_add_epi32(turned, _mm256_set1_epi32(first * 64 + 32)));
    let scaled = _mm256_srli_epi32::<6>(_mm256_sub_epi32(_mm256_slli_epi32::<5>(mixed), mixed));
    let bytes = bytes_of(_mm_packus_epi32(_mm256_castsi256_si128(scaled), _mm256_extracti128_si256::<1>(scaled)));
    _mm_packus_epi32(_mm256_castsi256_si128(bytes), _mm256_extracti128_si256::<1>(bytes))
}

// Each channel's ends, and the bits past them.
#[inline(always)]
fn ends<const M: usize>(block: u128) -> ([[i32; 4]; 3], u128) {
    let Mode { halves, apart, first, others, .. } = const { &MODES[M] };
    let mut stored = [0u32; 12];
    // Written out a field at a time, each at a place the compiler knows: as a loop, the ends take twice the block's rest.
    macro_rules! read {
        ($($at:literal)*) => {$(
            let (end, low, count, from) = const { field(&MODES[M], $at) };
            stored[end] |= ((block >> from) as u32 & ((1 << count) - 1)) << low;
        )*};
    }
    read!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24);
    const { assert!(MODES[M].fields.len() <= 25) };
    let held = (1u32 << first) - 1;
    let ends = std::array::from_fn(|c| {
        let base = stored[c * 4];
        std::array::from_fn(|end| {
            if end > 1 && !halves {
                return 0;
            }
            let mut value = stored[c * 4 + end];
            if *apart && end > 0 {
                let past = 32 - others[c];
                value = ((((value << past) as i32) >> past) as u32).wrapping_add(base) & held;
            }
            unquantised(value, *first)
        })
    });
    (ends, block >> const { field(&MODES[M], MODES[M].fields.len()).3 })
}

// The field of a mode at `at`, and the bit of a block it starts at; past the last, where they end.
const fn field(mode: &Mode, at: usize) -> (usize, u32, u32, u32) {
    let (mut from, mut before) = (mode.code_bits, 0);
    while before < at && before < mode.fields.len() {
        from += mode.fields[before].2;
        before += 1;
    }
    let (end, low, count) = if at < mode.fields.len() { mode.fields[at] } else { (0, 0, 0) };
    (end, low, count, from)
}

#[inline(always)]
fn unquantised(value: u32, wide: u32) -> i32 {
    if wide >= 15 {
        return value as i32;
    }
    let middle = ((value << 16) + 0x8000) >> wide;
    (if value == 0 { 0 } else if value == (1 << wide) - 1 { 0xffff } else { middle }) as i32
}
