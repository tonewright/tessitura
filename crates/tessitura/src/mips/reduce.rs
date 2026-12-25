// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use tessitura::mips::{Fold, Rules};
use tessitura::runner::each;
use tessitura::{Format, Image, InTurn, Runner, ViewMut};

use crate::Refusal;

// Fewer texels fold sooner than another thread wakes.
const BAND: usize = 1 << 12;

/// Level `level` of a chain built straight from a top level's stored bytes: each texel the rules applied to the square
/// of top texels under it, a `Cut` channel left as its share for `mips::finished`. The top is decoded a band at a time on
/// `runner`'s threads and never whole, a band being the rows one row of the level folds, or a few rows of a small one. For a file with
/// no lower levels; not a level of `chain`, which builds each level from the one above.
pub fn reduced(format: Format, width: u32, height: u32, top: &[u8], rules: &Rules, level: u32, runner: &dyn Runner) -> Result<Image, Refusal> {
    let wanted = format.bytes_for(width, height);
    if top.len() < wanted || width == 0 || height == 0 {
        return Err(Refusal::Level { wanted, found: top.len() });
    }
    let (across, side) = (width as usize, 1usize << level.min(30));
    let (out_w, out_h) = ((across >> level.min(31)).max(1), (height as usize >> level.min(31)).max(1));
    let whole = (4 / side).max(1);
    let together = (BAND / (across * side.min(height as usize))).next_multiple_of(whole).max(whole);
    let (row_height, row_bytes) = format.row_of(width);
    let fold = Fold::new(rules);
    let mut rgba = vec![0u8; out_w * out_h * 4];
    each(runner, rgba.chunks_mut(out_w * 4 * together).enumerate(), Vec::new, |texels: &mut Vec<u8>, (band, out)| {
        let from = band * together;
        let to = from + out.len() / (out_w * 4);
        let (first, last) = (from * side, if to == out_h { height as usize } else { to * side });
        texels.resize((last - first) * across * 4, 0);
        let bytes = &top[first / row_height as usize * row_bytes..last.div_ceil(row_height as usize) * row_bytes];
        format.decode_into(bytes, ViewMut::of(width, (last - first) as u32, texels), &InTurn).expect("a band's bytes are the level's, whose length is checked");
        for (row, out) in out.chunks_exact_mut(out_w * 4).enumerate() {
            let over = row * side..if from + row + 1 == out_h { last - first } else { (row + 1) * side };
            fold.row(&texels[over.start * across * 4..over.end * across * 4], across, side, out);
        }
    });
    Ok(Image { width: out_w as u32, height: out_h as u32, rgba })
}

#[cfg(test)]
mod tests;
