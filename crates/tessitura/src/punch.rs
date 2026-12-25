// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Texels;

/// One BC1 block in the mode whose fourth colour is clear: each texel whose alpha is 0 clear, the rest at their mean
/// colour.
pub fn bc1_punched(texels: &Texels) -> [u8; 8] {
    let kept: Vec<&[u8; 4]> = texels.iter().filter(|t| t[3] != 0).collect();
    let mean = |c: usize| match kept.len() {
        0 => 0,
        count => (kept.iter().map(|t| t[c] as usize).sum::<usize>() / count) as u8,
    };
    let clear = texels.iter().enumerate().map(|(i, t)| u16::from(t[3] == 0) << i).sum();
    bc1_one_colour([mean(0), mean(1), mean(2)], clear)
}

/// A BC1 block whose kept texels are all `colour`, the texels whose bit `clear` sets (row by row, the first texel the
/// lowest bit) clear, in the mode whose fourth colour is clear.
pub fn bc1_one_colour(colour: [u8; 3], clear: u16) -> [u8; 8] {
    let quantised = |v: u8, most: u16| ((v as u32 * most as u32 * 2 + 255) / 510) as u16;
    let colour = (quantised(colour[0], 31) << 11) + (quantised(colour[1], 63) << 5) + quantised(colour[2], 31);
    let indices: u32 = (0..16).map(|i| ((clear as u32 >> i & 1) * 3) << (2 * i)).sum();
    let mut block = [0u8; 8];
    block[..2].copy_from_slice(&colour.to_le_bytes());
    block[2..4].copy_from_slice(&colour.to_le_bytes());
    block[4..].copy_from_slice(&indices.to_le_bytes());
    block
}

#[cfg(test)]
mod tests;
