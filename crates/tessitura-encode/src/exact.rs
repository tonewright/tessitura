// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use tessitura::bc7_shapes::TWO_BITS;
use tessitura::{Format, Texels};

pub(crate) fn holds(format: Format, block: &[u8], texels: &Texels, exact: [bool; 4]) -> bool {
    let back = format.decode_block(block);
    back.iter().zip(texels).all(|(got, want)| (0..4).all(|c| !exact[c] || got[c] == want[c]))
}

pub(crate) fn error(block: &[u8; 16], texels: &Texels) -> u64 {
    Format::Bc7.decode_block(block).iter().zip(texels).map(|(got, want)| (0..4).map(|c| (got[c] as i64 - want[c] as i64).pow(2) as u64).sum::<u64>()).sum()
}

pub(crate) fn mode5(texels: &Texels, exact: [bool; 4]) -> Option<[u8; 16]> {
    let rotated = if exact[3] { 3 } else { (0..3).find(|&c| exact[c])? };
    let swap = |texel: [u8; 4]| {
        let mut t = texel;
        t.swap(rotated, 3);
        t
    };
    let inner: Texels = std::array::from_fn(|at| swap(texels[at]));
    let exact_inner = {
        let mut e = exact;
        e.swap(rotated, 3);
        e
    };

    let alphas: Vec<u8> = inner.iter().map(|t| t[3]).collect();
    let (low, high) = (*alphas.iter().min()?, *alphas.iter().max()?);
    let between = |w: u32| ((64 - w) * low as u32 + w * high as u32 + 32) >> 6;
    let grid = TWO_BITS.map(|weight| between(weight.into()));
    let mut alpha_index = [0u32; 16];
    for (index, &alpha) in alpha_index.iter_mut().zip(&alphas) {
        *index = grid.iter().rposition(|&g| g == alpha as u32)? as u32;
    }
    let (mut a0, mut a1) = (low, high);
    if alpha_index[0] >= 2 {
        std::mem::swap(&mut a0, &mut a1);
        alpha_index.iter_mut().for_each(|i| *i = 3 - *i);
    }

    let mut ends = [[0u8; 2]; 3];
    for c in 0..3 {
        let values = inner.iter().map(|t| t[c]);
        let (lo, hi) = (values.clone().min()?, values.max()?);
        if exact_inner[c] {
            if lo != hi || expand(lo >> 1) != lo {
                return None;
            }
            ends[c] = [lo >> 1, lo >> 1];
        } else {
            ends[c] = [quantise(lo), quantise(hi)];
        }
    }
    let colour = |end: usize| [expand(ends[0][end]), expand(ends[1][end]), expand(ends[2][end])];
    let (from, to) = (colour(0), colour(1));
    let mut colour_index: [u32; 16] = std::array::from_fn(|at| nearest(&from, &to, &inner[at]));
    if colour_index[0] >= 2 {
        for end in &mut ends {
            end.swap(0, 1);
        }
        colour_index.iter_mut().for_each(|i| *i = 3 - *i);
    }

    let mut bits = Bits::default();
    bits.put(1 << 5, 6);
    bits.put(if rotated == 3 { 0 } else { rotated as u32 + 1 }, 2);
    for end in ends {
        bits.put(end[0] as u32, 7);
        bits.put(end[1] as u32, 7);
    }
    bits.put(a0 as u32, 8);
    bits.put(a1 as u32, 8);
    for indices in [colour_index, alpha_index] {
        for (at, index) in indices.iter().enumerate() {
            bits.put(*index, if at == 0 { 1 } else { 2 });
        }
    }
    let block = bits.bytes;
    holds(Format::Bc7, &block, texels, exact).then_some(block)
}

fn expand(seven: u8) -> u8 {
    (seven << 1) | (seven >> 6)
}

fn quantise(value: u8) -> u8 {
    ((value as u32 * 127 + 127) / 255) as u8
}

fn nearest(from: &[u8; 3], to: &[u8; 3], texel: &[u8; 4]) -> u32 {
    let at = |w: u32, c: usize| ((64 - w) * from[c] as u32 + w * to[c] as u32 + 32) >> 6;
    (0..4u32)
        .min_by_key(|&i| (0..3).map(|c| (at(TWO_BITS[i as usize].into(), c) as i32 - texel[c] as i32).pow(2)).sum::<i32>())
        .unwrap_or(0)
}

#[derive(Default)]
struct Bits {
    bytes: [u8; 16],
    at: usize,
}

impl Bits {
    fn put(&mut self, value: u32, count: usize) {
        for bit in 0..count {
            if value >> bit & 1 == 1 {
                self.bytes[(self.at + bit) / 8] |= 1 << ((self.at + bit) % 8);
            }
        }
        self.at += count;
    }
}

#[cfg(test)]
mod tests;
