// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use tessitura::{Format, Image, Rect, Texels};
use rayon::prelude::*;

use crate::blocks::{check, encode, encode_regions, Encoded, Target};
use crate::Refusal;

/// Encodes an edited image over `shipped`, the level it was decoded from, in `target`'s format and the image's size. A
/// block whose texels did not change keeps its bytes, so it loses no quality. Only the others are encoded.
/// A format without blocks is written anew.
pub fn encode_over(image: &Image, target: Target, shipped: &[u8]) -> Result<Encoded, Refusal> {
    let (side, size) = target.format.unit();
    if side != 4 {
        return encode(image, target);
    }
    check(image)?;
    let wanted = target.format.bytes_for(image.width, image.height);
    if shipped.len() != wanted {
        return Err(Refusal::Level { wanted, found: shipped.len() });
    }
    let across = image.width.div_ceil(4) as usize;
    let changed: Vec<Rect> = shipped.par_chunks(across * size).enumerate().flat_map_iter(|(row, blocks)| runs(image, target.format, row, blocks.chunks_exact(size))).collect();
    let mut level = shipped.to_vec();
    let inexact = encode_regions(image, target, &changed, &mut level)?;
    Ok(Encoded { level, inexact })
}

fn runs<'a>(image: &Image, format: Format, row: usize, blocks: impl Iterator<Item = &'a [u8]>) -> Vec<Rect> {
    let y = row as u32 * 4;
    let tall = 4.min(image.height - y);
    let mut runs: Vec<Rect> = Vec::new();
    for (col, block) in blocks.enumerate() {
        let x = col as u32 * 4;
        if holds(image, &format.decode_block(block), format.channels() as usize, x, y) {
            continue;
        }
        let wide = 4.min(image.width - x);
        match runs.last_mut() {
            Some(run) if run.x + run.width == x => run.width += wide,
            _ => runs.push(Rect { x, y, width: wide, height: tall }),
        }
    }
    runs
}

fn holds(image: &Image, texels: &Texels, channels: usize, x: u32, y: u32) -> bool {
    let inside = |at: &u32| x + at % 4 < image.width && y + at / 4 < image.height;
    (0..16).filter(inside).all(|at| {
        let from = (((y + at / 4) * image.width + x + at % 4) * 4) as usize;
        image.rgba[from..from + channels] == texels[at as usize][..channels]
    })
}

#[cfg(test)]
mod tests;
