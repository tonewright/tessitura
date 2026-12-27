// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use intel_tex_2::{bc1, bc3, bc4, bc5, bc7, RSurface, RgSurface, RgbaSurface};
use rayon::prelude::*;
use tessitura::{Format, Image, Rect, Texels};

use crate::exact;
use crate::keep;
use crate::memo::{Coded, Key, Memo};
use crate::once::once;
use crate::Refusal;

/// How hard the encoder searches: `Draft` for a picture shown at once and replaced by a `Basic` one, `Basic` for
/// most work, `Slow` for a file kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    /// The fastest there is.
    Draft,
    /// Near the best, at a fair price.
    Basic,
    /// The best, many times slower.
    Slow,
}

/// What a level is encoded into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    /// The format its blocks or texels are stored in.
    pub format: Format,
    /// How hard BC7's encoder searches; no other format's reads it.
    pub quality: Quality,
    /// Every texel's alpha is 255, so BC7 may spend its bits on colour alone.
    pub opaque: bool,
    /// Channels a decode must give back exactly, as a shader may compare them with constants: each block that drifts is
    /// written again by a mode that holds them, where one can.
    pub exact: [bool; 4],
    /// BC1 may write an alpha of 0 as a clear texel, an alpha of 255 kept ([`tessitura::bc1_punched`]); otherwise BC1
    /// refuses any texel not opaque.
    pub punched: bool,
    /// A format of sixteen bits a channel may be written at a byte a channel, as [`crate::encodes_coarsely`] says;
    /// otherwise it is refused.
    pub coarse: bool,
}

impl Target {
    /// `format` at `quality`, opaque when every texel of `image` is, no channel held exact, nothing punched or coarse.
    pub fn for_image(format: Format, quality: Quality, image: &Image) -> Self {
        Self { format, quality, opaque: image.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255), exact: [false; 4], punched: false, coarse: false }
    }
}

/// A level's bytes, and how many of its blocks could not give back an exact channel exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoded {
    /// The level as a file stores it.
    pub level: Vec<u8>,
    /// How many of its blocks drifted in a channel asked to be exact.
    pub inexact: usize,
}

/// Encodes one level. If a side is not a multiple of 4, its last row or column is repeated to fill the blocks.
pub fn encode(image: &Image, target: Target) -> Result<Encoded, Refusal> {
    encode_levels(&[(image, target)], None).map(|mut levels| levels.remove(0))
}

/// Encodes several levels, each with the bytes [`encode`] gives. For BC7 this is faster than one call for each, as a small
/// level cannot keep every core busy. With a `memo`, BC7 blocks it holds are taken from it and new ones are added. If
/// one level fails, all do.
pub fn encode_levels(levels: &[(&Image, Target)], memo: Option<&mut Memo>) -> Result<Vec<Encoded>, Refusal> {
    levels.iter().try_for_each(|(image, _)| check(image))?;
    let mut made: Vec<Encoded> = levels.iter().map(|(image, target)| Encoded { level: vec![0; target.format.bytes_for(image.width, image.height)], inexact: 0 }).collect();
    let whole = |image: &Image| Rect { x: 0, y: 0, width: image.width, height: image.height };
    let work = levels.iter().zip(&mut made).enumerate();
    let work = work.map(|(nth, (&(image, target), made))| Work::new(nth, image, target, &[whole(image)], &mut made.level)).collect::<Result<_, _>>()?;
    worked(work, memo).into_iter().for_each(|(nth, inexact)| made[nth].inexact += inexact);
    Ok(made)
}

/// Encodes the blocks that `rect` touches into `level`, and leaves the others as they are. Returns how many of them could
/// not keep an exact channel exact.
pub fn encode_region(image: &Image, target: Target, rect: Rect, level: &mut [u8]) -> Result<usize, Refusal> {
    encode_regions(image, target, &[rect], level)
}

/// [`encode_region`] for several rectangles at once. A block that several touch is encoded once.
pub fn encode_regions(image: &Image, target: Target, rects: &[Rect], level: &mut [u8]) -> Result<usize, Refusal> {
    check(image)?;
    let work = Work::new(0, image, target, rects, level)?;
    Ok(worked(vec![work], None).into_iter().map(|(_, inexact)| inexact).sum())
}

// A level, or its rows from `first` on, and the spans of blocks, or of texels where a format has none, to write in each.
pub(crate) struct Work<'a> {
    pub nth: usize,
    pub image: &'a Image,
    pub target: Target,
    pub first: usize,
    pub spans: Vec<Vec<(usize, usize)>>,
    pub level: &'a mut [u8],
}

impl<'a> Work<'a> {
    fn new(nth: usize, image: &'a Image, target: Target, rects: &[Rect], level: &'a mut [u8]) -> Result<Self, Refusal> {
        let format = target.format;
        let wanted = format.bytes_for(image.width, image.height);
        if level.len() != wanted {
            return Err(Refusal::Level { wanted, found: level.len() });
        }
        let outside = |rect: &Rect| {
            rect.x.checked_add(rect.width).is_none_or(|r| r > image.width) || rect.y.checked_add(rect.height).is_none_or(|b| b > image.height)
        };
        if rects.iter().any(outside) {
            return Err(Refusal::Region);
        }
        if !(crate::encodes(format) || target.coarse && crate::encodes_coarsely(format)) {
            return Err(Refusal::Format(format));
        }
        let rects: Vec<Rect> = rects.iter().copied().filter(|rect| rect.width > 0 && rect.height > 0).collect();
        if format == Format::Bc1 && !rects.iter().all(|rect| held_within(image, *rect, target.punched)) {
            return Err(Refusal::Alpha);
        }
        Ok(Self { nth, image, target: Target { exact: held(target), ..target }, first: 0, spans: spans(image, format.unit().0, &rects), level })
    }

    pub(crate) fn across(&self) -> usize {
        self.image.width.div_ceil(4) as usize
    }
}

fn spans(image: &Image, side: u32, rects: &[Rect]) -> Vec<Vec<(usize, usize)>> {
    let mut spans: Vec<Vec<(usize, usize)>> = vec![Vec::new(); image.height.div_ceil(side) as usize];
    for rect in rects {
        let columns = ((rect.x / side) as usize, (rect.x + rect.width).div_ceil(side) as usize);
        spans[(rect.y / side) as usize..(rect.y + rect.height).div_ceil(side) as usize].iter_mut().for_each(|row| row.push(columns));
    }
    for row in &mut spans {
        row.sort_unstable();
        row.dedup_by(|next, kept| {
            let joined = next.0 <= kept.1;
            kept.1 = if joined { kept.1.max(next.1) } else { kept.1 };
            joined
        });
    }
    spans
}

// How many blocks could not give back an exact channel exactly, by `Work::nth`.
fn worked(work: Vec<Work>, memo: Option<&mut Memo>) -> Vec<(usize, usize)> {
    let (searched, others): (Vec<Work>, Vec<Work>) = work.into_iter().partition(|work| work.target.format == Format::Bc7);
    let mut inexact = once(searched, memo);
    for mut work in others {
        if work.target.format.unit().0 == 1 {
            copy(&mut work);
        } else {
            inexact.push((work.nth, by_rows(&mut work)));
        }
    }
    inexact
}

pub(crate) fn check(image: &Image) -> Result<(), Refusal> {
    let wanted = image.width as usize * image.height as usize * 4;
    if image.rgba.len() != wanted || wanted == 0 {
        return Err(Refusal::Image { wanted, found: image.rgba.len() });
    }
    Ok(())
}

fn held_within(image: &Image, rect: Rect, punched: bool) -> bool {
    let (x0, x1) = ((rect.x / 4 * 4) as usize, ((rect.x + rect.width).div_ceil(4) * 4).min(image.width) as usize);
    let (y0, y1) = ((rect.y / 4 * 4) as usize, ((rect.y + rect.height).div_ceil(4) * 4).min(image.height) as usize);
    let held = |alpha: u8| alpha == 255 || punched && alpha == 0;
    (y0..y1).all(|y| (x0..x1).all(|x| held(image.rgba[(y * image.width as usize + x) * 4 + 3])))
}

fn copy(work: &mut Work) {
    let (image, format, width) = (work.image, work.target.format, work.image.width as usize);
    let texel = format.unit().1;
    work.level.par_chunks_mut(width * texel).zip(&work.spans).enumerate().filter(|(_, (_, spans))| !spans.is_empty()).for_each(|(y, (out, spans))| {
        for &(first, last) in spans {
            for x in first..last {
                let at = (y * width + x) * 4;
                let p = &image.rgba[at..at + 4];
                let to = &mut out[x * texel..(x + 1) * texel];
                match format {
                    Format::Rgba8 => to.copy_from_slice(p),
                    Format::Bgra8 => to.copy_from_slice(&[p[2], p[1], p[0], p[3]]),
                    Format::Rg8 => to.copy_from_slice(&p[..2]),
                    Format::Rgba16 | Format::Rg16 => to.as_chunks_mut::<2>().0.iter_mut().zip(p).for_each(|(wide, &byte)| *wide = [byte; 2]),
                    _ => to[0] = p[0],
                }
            }
        }
    });
}

fn by_rows(work: &mut Work) -> usize {
    let (image, target, across) = (work.image, work.target, work.across());
    let (_, size) = target.format.unit();
    work.level
        .par_chunks_mut(across * size)
        .zip(&work.spans)
        .enumerate()
        .filter(|(_, (_, spans))| !spans.is_empty())
        .map(|(row, (out, spans))| {
            let mut inexact = 0;
            for &(first, last) in spans {
                let span = last - first;
                let strip = strip(image, row, first, span);
                let blocks = &mut out[first * size..last * size];
                compress_strip(&strip, span as u32 * 4, target, blocks);
                if target.exact.contains(&true) {
                    inexact += blocks.chunks_exact(size).enumerate().filter(|(at, block)| !exact::holds(target.format, block, &texels_of(&strip, span, *at), target.exact)).count();
                }
            }
            inexact
        })
        .sum()
}

fn texels_of(strip: &[u8], span: usize, at: usize) -> Texels {
    std::array::from_fn(|i| {
        let p = ((i / 4) * span * 4 + at * 4 + i % 4) * 4;
        [strip[p], strip[p + 1], strip[p + 2], strip[p + 3]]
    })
}

fn strip(image: &Image, row: usize, first: usize, span: usize) -> Vec<u8> {
    let (width, height) = (image.width as usize, image.height as usize);
    let mut strip = Vec::with_capacity(span * 16 * 4);
    for line in 0..4 {
        let y = (row * 4 + line).min(height - 1);
        let from = first * 4;
        let to = ((first + span) * 4).min(width);
        let source = &image.rgba[(y * width + from) * 4..(y * width + to) * 4];
        strip.extend_from_slice(source);
        let edge = [source[source.len() - 4], source[source.len() - 3], source[source.len() - 2], source[source.len() - 1]];
        for _ in to..(first + span) * 4 {
            strip.extend_from_slice(&edge);
        }
    }
    strip
}

pub(crate) fn texels(image: &Image, row: usize, col: usize) -> [u8; 64] {
    let (width, height) = (image.width as usize, image.height as usize);
    let mut out = [0u8; 64];
    if (col + 1) * 4 <= width && (row + 1) * 4 <= height {
        for (line, out) in out.as_chunks_mut::<16>().0.iter_mut().enumerate() {
            out.copy_from_slice(&image.rgba[((row * 4 + line) * width + col * 4) * 4..][..16]);
        }
        return out;
    }
    for (at, texel) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((col * 4 + at % 4).min(width - 1), (row * 4 + at / 4).min(height - 1));
        texel.copy_from_slice(&image.rgba[(y * width + x) * 4..][..4]);
    }
    out
}

pub(crate) fn coded(keys: &[&Key], target: Target) -> Vec<Coded> {
    let mut strip = Vec::with_capacity(keys.len() * 64);
    for line in 0..4 {
        keys.iter().for_each(|(texels, _)| strip.extend_from_slice(&texels[line * 16..(line + 1) * 16]));
    }
    let mut blocks = vec![0u8; keys.len() * 16];
    compress_strip(&strip, keys.len() as u32 * 4, target, &mut blocks);
    let exact = target.exact.contains(&true);
    let coded = keys.iter().zip(blocks.as_chunks::<16>().0);
    coded
        .map(|((texels, floor), &(mut bytes))| {
            let inexact = exact && !keep_exact(texels.as_chunks::<4>().0.first_chunk().expect("a block is sixteen texels"), target, floor, &mut bytes);
            Coded { bytes, inexact }
        })
        .collect()
}

fn held(target: Target) -> [bool; 4] {
    let stored = match target.format {
        Format::Bc4 | Format::R8 => [true, false, false, false],
        Format::Bc5 => [true, true, false, false],
        _ => [true; 4],
    };
    std::array::from_fn(|c| target.exact[c] && stored[c])
}

fn keep_exact(texels: &Texels, target: Target, floor: &[u8], block: &mut [u8]) -> bool {
    if exact::holds(target.format, block, texels, target.exact) {
        return true;
    }
    let error = |candidate: &[u8; 16]| exact::error(candidate, texels);
    let repairs = [exact::mode5(texels, target.exact), keep::from_floor(floor, texels, target.exact)];
    match repairs.into_iter().flatten().min_by_key(error) {
        Some(repaired) => {
            block.copy_from_slice(&repaired);
            true
        }
        None => false,
    }
}

fn compress_strip(strip: &[u8], width: u32, target: Target, blocks: &mut [u8]) {
    let rgba = RgbaSurface { data: strip, width, height: 4, stride: width * 4 };
    match target.format {
        Format::Bc7 => bc7::compress_blocks_into(&settings(target), &rgba, blocks),
        Format::Bc1 => {
            bc1::compress_blocks_into(&rgba, blocks);
            if !target.punched {
                return;
            }
            for (at, block) in blocks.as_chunks_mut::<8>().0.iter_mut().enumerate() {
                let texels = texels_of(strip, width as usize / 4, at);
                if texels.iter().any(|t| t[3] == 0) {
                    *block = tessitura::bc1_punched(&texels);
                }
            }
        }
        Format::Bc3 => bc3::compress_blocks_into(&rgba, blocks),
        Format::Bc4 => {
            let red: Vec<u8> = strip.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
            bc4::compress_blocks_into(&RSurface { data: &red, width, height: 4, stride: width }, blocks);
        }
        Format::Bc5 => {
            let pairs: Vec<u8> = strip.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1]]).collect();
            bc5::compress_blocks_into(&RgSurface { data: &pairs, width, height: 4, stride: width * 2 }, blocks);
        }
        _ => unreachable!("only block formats reach the compressor"),
    }
}

fn settings(target: Target) -> bc7::EncodeSettings {
    match (target.opaque, target.quality) {
        (true, Quality::Draft) => bc7::opaque_ultra_fast_settings(),
        (true, Quality::Basic) => bc7::opaque_basic_settings(),
        (true, Quality::Slow) => bc7::opaque_slow_settings(),
        (false, Quality::Draft) => bc7::alpha_ultra_fast_settings(),
        (false, Quality::Basic) => bc7::alpha_basic_settings(),
        (false, Quality::Slow) => bc7::alpha_slow_settings(),
    }
}

#[cfg(test)]
mod tests;
