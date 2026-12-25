// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use intel_tex_2::{bc1, bc3, bc4, bc5, bc7, RSurface, RgSurface, RgbaSurface};
use rayon::prelude::*;
use tessitura::{Format, Image, Rect, Texels};

use crate::exact;
use crate::keep;
use crate::memo::{once, Coded, Key, Known};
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

/// Blocks already encoded, by the texels each holds and the target it was encoded into: a block met again, in the same
/// level or in any encoded after it with this memo, takes the bytes it was given, which are the bytes encoding it again
/// gives, as every block is encoded alone.
#[derive(Default)]
pub struct Memo {
    targets: Vec<(Target, Known)>,
}

impl Memo {
    fn of(&mut self, target: Target) -> &mut Known {
        let at = match self.targets.iter().position(|(t, _)| *t == target) {
            Some(at) => at,
            None => {
                self.targets.push((target, Known::default()));
                self.targets.len() - 1
            }
        };
        &mut self.targets[at].1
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

/// One level: a surface whose sides are not whole blocks is padded by repeating its last row and column.
pub fn encode(image: &Image, target: Target) -> Result<Encoded, Refusal> {
    whole(image, target, None)
}

/// [`encode`], each block `memo` already holds taken from it and each new one kept in it.
pub fn encode_with(image: &Image, target: Target, memo: &mut Memo) -> Result<Encoded, Refusal> {
    whole(image, target, Some(memo))
}

fn whole(image: &Image, target: Target, memo: Option<&mut Memo>) -> Result<Encoded, Refusal> {
    check(image)?;
    let mut level = vec![0; target.format.bytes_for(image.width, image.height)];
    let whole = Rect { x: 0, y: 0, width: image.width, height: image.height };
    let inexact = regions(image, target, &[whole], &mut level, memo)?;
    Ok(Encoded { level, inexact })
}

/// Encodes again, into `level`, every block `rect` touches, every other block keeping its bytes; how many blocks could
/// not give back an exact channel exactly.
pub fn encode_region(image: &Image, target: Target, rect: Rect, level: &mut [u8]) -> Result<usize, Refusal> {
    encode_regions(image, target, &[rect], level)
}

/// [`encode_region`] over every rectangle of `rects` at once, a block several touch encoded once.
pub fn encode_regions(image: &Image, target: Target, rects: &[Rect], level: &mut [u8]) -> Result<usize, Refusal> {
    regions(image, target, rects, level, None)
}

fn regions(image: &Image, target: Target, rects: &[Rect], level: &mut [u8], memo: Option<&mut Memo>) -> Result<usize, Refusal> {
    check(image)?;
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
    let rects: Vec<Rect> = rects.iter().copied().filter(|rect| rect.width > 0 && rect.height > 0).collect();
    match format {
        _ if !(crate::encodes(format) || target.coarse && crate::encodes_coarsely(format)) => Err(Refusal::Format(format)),
        Format::Rgba8 | Format::Bgra8 | Format::Rg8 | Format::R8 | Format::Rgba16 | Format::Rg16 => {
            copy(image, format, &rects, level);
            Ok(0)
        }
        Format::Bc1 if !rects.iter().all(|rect| held_within(image, *rect, target.punched)) => Err(Refusal::Alpha),
        _ => Ok(compress(image, target, &rects, level, memo)),
    }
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

fn copy(image: &Image, format: Format, rects: &[Rect], level: &mut [u8]) {
    let texel = format.unit().1;
    let mut spans: Vec<Vec<(usize, usize)>> = vec![Vec::new(); image.height as usize];
    for rect in rects {
        for row in &mut spans[rect.y as usize..(rect.y + rect.height) as usize] {
            row.push((rect.x as usize, (rect.x + rect.width) as usize));
        }
    }
    let width = image.width as usize;
    level.par_chunks_mut(width * texel).zip(spans.par_iter()).enumerate().filter(|(_, (_, spans))| !spans.is_empty()).for_each(|(y, (out, spans))| {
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

fn compress(image: &Image, target: Target, rects: &[Rect], level: &mut [u8], memo: Option<&mut Memo>) -> usize {
    let (_, size) = target.format.unit();
    let across = image.width.div_ceil(4) as usize;
    let rows = image.height.div_ceil(4) as usize;
    let mut spans: Vec<Vec<(usize, usize)>> = vec![Vec::new(); rows];
    for rect in rects {
        let (first, last) = (rect.x as usize / 4, (rect.x + rect.width).div_ceil(4) as usize);
        for row in &mut spans[rect.y as usize / 4..(rect.y + rect.height).div_ceil(4) as usize] {
            row.push((first, last));
        }
    }
    for row in &mut spans {
        row.sort_unstable();
        row.dedup_by(|next, kept| {
            let joined = next.0 <= kept.1;
            kept.1 = if joined { kept.1.max(next.1) } else { kept.1 };
            joined
        });
    }
    let target = Target { exact: held(target), ..target };
    let floored = target.exact.contains(&true);
    let Some(memo) = memo else { return by_rows(image, target, &spans, level) };
    let cols = |row: usize| spans[row].iter().flat_map(|&(first, last)| first..last);
    let tall = (BAND / across).max(1);
    let known = memo.of(target);
    let mut inexact = 0;
    for band in (0..rows).step_by(tall).map(|first| first..(first + tall).min(rows)) {
        let shipped = &*level;
        let floor = |row: usize, col: usize| {
            let mut floor = [0u8; 16];
            if floored {
                floor[..size].copy_from_slice(&shipped[(row * across + col) * size..][..size]);
            }
            floor
        };
        let keys: Vec<Key> = band.clone().into_par_iter().map(|row| cols(row).map(|col| (texels(image, row, col), floor(row, col))).collect::<Vec<_>>()).collect::<Vec<_>>().concat();
        let coded = once(&keys, known, |chunk| coded(chunk, target));
        let mut rest = coded.as_slice();
        let per_row: Vec<&[Coded]> = band
            .clone()
            .map(|row| {
                let (now, later) = rest.split_at(spans[row].iter().map(|(first, last)| last - first).sum());
                rest = later;
                now
            })
            .collect();
        inexact += level[band.start * across * size..band.end * across * size]
            .par_chunks_mut(across * size)
            .zip(band.into_par_iter().zip(per_row))
            .map(|(out, (row, coded))| {
                let mut inexact = 0;
                for (col, coded) in cols(row).zip(coded) {
                    out[col * size..(col + 1) * size].copy_from_slice(&coded.bytes[..size]);
                    inexact += usize::from(coded.inexact);
                }
                inexact
            })
            .sum::<usize>();
    }
    inexact
}

const BAND: usize = 1 << 18;

fn by_rows(image: &Image, target: Target, spans: &[Vec<(usize, usize)>], level: &mut [u8]) -> usize {
    let (_, size) = target.format.unit();
    let across = image.width.div_ceil(4) as usize;
    let floored = target.exact.contains(&true);
    level
        .par_chunks_mut(across * size)
        .zip(spans.par_iter())
        .enumerate()
        .filter(|(_, (_, spans))| !spans.is_empty())
        .map(|(row, (out, spans))| {
            let mut inexact = 0;
            for &(first, last) in spans {
                let span = last - first;
                let strip = strip(image, row, first, span);
                let blocks = &mut out[first * size..last * size];
                let floor = floored.then(|| blocks.to_vec());
                compress_strip(&strip, span as u32 * 4, target, blocks);
                let Some(floor) = floor else { continue };
                for (at, block) in blocks.chunks_exact_mut(size).enumerate() {
                    let texels: Texels = std::array::from_fn(|i| {
                        let p = ((i / 4) * span * 4 + at * 4 + i % 4) * 4;
                        [strip[p], strip[p + 1], strip[p + 2], strip[p + 3]]
                    });
                    inexact += usize::from(!keep_exact(&texels, target, &floor[at * size..(at + 1) * size], block));
                }
            }
            inexact
        })
        .sum()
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

fn texels(image: &Image, row: usize, col: usize) -> [u8; 64] {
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

fn coded(chunk: &[&Key], target: Target) -> Vec<Coded> {
    let (_, size) = target.format.unit();
    let mut strip = Vec::with_capacity(chunk.len() * 64);
    for line in 0..4 {
        chunk.iter().for_each(|(texels, _)| strip.extend_from_slice(&texels[line * 16..(line + 1) * 16]));
    }
    let mut blocks = vec![0u8; chunk.len() * size];
    compress_strip(&strip, chunk.len() as u32 * 4, target, &mut blocks);
    chunk
        .iter()
        .zip(blocks.chunks_exact_mut(size))
        .map(|((texels, floor), block)| {
            let texels: Texels = std::array::from_fn(|i| [texels[i * 4], texels[i * 4 + 1], texels[i * 4 + 2], texels[i * 4 + 3]]);
            let inexact = target.exact.contains(&true) && !keep_exact(&texels, target, &floor[..size], block);
            let mut bytes = [0u8; 16];
            bytes[..size].copy_from_slice(block);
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
    if target.format != Format::Bc7 {
        return false;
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
                let texels: Texels = std::array::from_fn(|i| {
                    let p = ((i / 4) * width as usize + at * 4 + i % 4) * 4;
                    [strip[p], strip[p + 1], strip[p + 2], strip[p + 3]]
                });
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
