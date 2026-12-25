// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::floats::unit_byte;
use crate::Format;

#[cfg(target_arch = "x86_64")]
mod avx2;
#[cfg(target_arch = "x86_64")]
mod bc6h;

/// One block's sixteen texels, row by row.
pub type Texels = [[u8; 4]; 16];

impl Format {
    /// The texels of one stored block as the GPU samples them: interpolated with its rounding, a channel the format
    /// lacks 0 and a missing alpha 255; BC6H and a signed block clamped to zero and one. A format with no blocks reads as zeros.
    pub fn decode_block(self, block: &[u8]) -> Texels {
        let mut out = [0u8; 64];
        one(self, block, &mut out);
        std::array::from_fn(|at| [out[at * 4], out[at * 4 + 1], out[at * 4 + 2], out[at * 4 + 3]])
    }
}

/// One unit of DXGI `format` that every pixel of it reads as colour and alpha zero; none for a format without alpha.
pub fn clear_unit(format: u32) -> Option<&'static [u8]> {
    const BC1: [u8; 8] = [0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
    const BC7: [u8; 16] = [0x40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    const ZERO: [u8; 16] = [0; 16];
    match Format::from_dxgi(format)? {
        Format::Bc1 => Some(&BC1),
        Format::Bc2 | Format::Bc3 => Some(&ZERO),
        Format::Bc7 => Some(&BC7),
        Format::Rgba8 | Format::Bgra8 => Some(&ZERO[..4]),
        _ => None,
    }
}

pub(crate) fn band(format: Format, bytes: &[u8], width: usize, out: &mut [u8], pitch: usize) {
    let (whole, size) = (width / 4, format.unit().1);
    for (blocks, out) in bytes.chunks_exact(width.div_ceil(4) * size).zip(out.chunks_mut(pitch.saturating_mul(4))) {
        let lines = out.len().div_ceil(pitch);
        let straight = if lines == 4 { whole } else { 0 };
        let (inside, partial) = blocks.split_at(straight * size);
        if straight > 0 {
            row(format, inside, out, pitch);
        }
        let mut texels = [0u8; 64];
        for (at, block) in (straight..).zip(partial.chunks_exact(size)) {
            one(format, block, &mut texels);
            let wide = 4.min(width - at * 4) * 4;
            for line in 0..lines {
                out[line * pitch + at * 16..][..wide].copy_from_slice(&texels[line * 16..][..wide]);
            }
        }
    }
}

// One block, its rows sixteen bytes apart. BC1's kernel mixes eight blocks' colours at once, which one alone does not pay for.
fn one(format: Format, block: &[u8], out: &mut [u8; 64]) {
    match format {
        Format::Bc1 => into(format, block, out, 16),
        _ if format.unit().0 == 4 => row(format, &block[..format.unit().1], out, 16),
        _ => {}
    }
}

// Whole blocks side by side, each as `into` decodes it.
#[allow(unsafe_code)]
fn row(format: Format, blocks: &[u8], out: &mut [u8], pitch: usize) {
    if format == Format::Bc7 {
        return crate::bc7::row(blocks, out, pitch);
    }
    #[cfg(target_arch = "x86_64")]
    if crate::avx2::had() {
        let (halves, wholes) = (blocks.as_chunks::<8>().0, blocks.as_chunks::<16>().0);
        // SAFETY: the processor has AVX2 and F16C, which are all these calls ask for.
        unsafe {
            match format {
                Format::Bc1 => return avx2::colour(halves, out, pitch),
                Format::Bc2 => return avx2::colour_and_alpha::<false>(wholes, out, pitch),
                Format::Bc3 => return avx2::colour_and_alpha::<true>(wholes, out, pitch),
                Format::Bc4 => return avx2::red::<false>(halves, out, pitch),
                Format::Bc4Snorm => return avx2::red::<true>(halves, out, pitch),
                Format::Bc5 => return avx2::red_and_green::<false>(wholes, out, pitch),
                Format::Bc5Snorm => return avx2::red_and_green::<true>(wholes, out, pitch),
                Format::Bc6h => return bc6h::row(wholes, out, pitch),
                _ => {}
            }
        }
    }
    plain(format, blocks, out, pitch);
}

fn plain(format: Format, blocks: &[u8], out: &mut [u8], pitch: usize) {
    blocks.chunks_exact(format.unit().1).enumerate().for_each(|(at, block)| into(format, block, &mut out[at * 16..], pitch));
}

fn into(format: Format, block: &[u8], out: &mut [u8], pitch: usize) {
    let mut put = |texel: &dyn Fn(usize) -> [u8; 4]| {
        for at in 0..16 {
            out[at / 4 * pitch + at % 4 * 4..][..4].copy_from_slice(&texel(at));
        }
    };
    match format {
        Format::Bc1 => bcdec_rs::bc1(block, out, pitch),
        Format::Bc2 => bcdec_rs::bc2(block, out, pitch),
        Format::Bc3 => {
            // `bcdec_rs::bc3` cuts this alpha down where it rounds BC4's red, which is the same block; its colour is BC2's.
            let mut alpha = [0u8; 16];
            bcdec_rs::bc4(block, &mut alpha, 4, false);
            bcdec_rs::bc2(block, out, pitch);
            (0..16).for_each(|at| out[at / 4 * pitch + at % 4 * 4 + 3] = alpha[at]);
        }
        Format::Bc7 => crate::bc7::row(&block[..16], out, pitch),
        Format::Bc4 => {
            let mut red = [0u8; 16];
            bcdec_rs::bc4(block, &mut red, 4, false);
            put(&|at| [red[at], 0, 0, 255]);
        }
        Format::Bc5 => {
            let mut pairs = [0u8; 32];
            bcdec_rs::bc5(block, &mut pairs, 8, false);
            put(&|at| [pairs[at * 2], pairs[at * 2 + 1], 0, 255]);
        }
        Format::Bc4Snorm => {
            let mut red = [0f32; 16];
            bcdec_rs::bc4_float(block, &mut red, 4, true);
            put(&|at| [unit_byte(red[at]), 0, 0, 255]);
        }
        Format::Bc5Snorm => {
            let mut pairs = [0f32; 32];
            bcdec_rs::bc5_float(block, &mut pairs, 8, true);
            put(&|at| [unit_byte(pairs[at * 2]), unit_byte(pairs[at * 2 + 1]), 0, 255]);
        }
        Format::Bc6h => {
            let mut rgb = [0f32; 48];
            bcdec_rs::bc6h_float(block, &mut rgb, 12, false);
            put(&|at| [unit_byte(rgb[at * 3]), unit_byte(rgb[at * 3 + 1]), unit_byte(rgb[at * 3 + 2]), 255]);
        }
        Format::Rgba8 | Format::Bgra8 | Format::Rgba16f | Format::Rgba16 | Format::Rg16 | Format::Rg16Snorm | Format::Rg8 | Format::Rg11b10f | Format::R8 | Format::R32Uint => {}
    }
}

#[cfg(test)]
mod tests;
