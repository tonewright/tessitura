// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The levels below an image, each half the one above: sides halved and rounded down, an odd last row or column
//! folded into the last, each channel carried down by its own rule.
//!
//! ```
//! use tessitura::mips::{chain, Rule, Rules};
//! use tessitura::Image;
//!
//! let top = Image { width: 2, height: 2, rgba: [[0, 0, 0, 255], [255, 255, 255, 255]].concat().repeat(2) };
//! let colour = Rules { channels: [Rule::Linear, Rule::Linear, Rule::Linear, Rule::Opacity] };
//! let levels = chain(top.view(), &colour, u32::MAX);
//! assert_eq!(levels[0].rgba, [188, 188, 188, 255]); // half of the light, not half of the byte
//! ```

use std::ops::Range;
use std::sync::Mutex;

use crate::runner::{each, lent, InTurn};
use crate::{light, Header, Image, Rect, Refusal, View};

mod reduce;
mod squares;

pub use reduce::reduced;

/// How one channel is carried to the level below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Rule {
    /// Averaged as stored.
    Average,
    /// Averaged in linear light: a colour stored gamma-encoded.
    Linear,
    /// The value most of the texels above hold: a category, never blended into a value nobody wrote.
    Majority,
    /// One axis of a tangent-space normal stored as `v * 2 - 1`; the first two such channels are averaged as vectors
    /// and renormalised.
    Normal,
    /// Opacity a pass tests against this value: averaged, then scaled so the share of texels at or above it stays the
    /// top level's.
    Coverage(u8),
    /// How much of the texel shows: averaged, and every averaged channel weighted by it, the plain mean where nothing
    /// shows.
    Opacity,
    /// Alpha a pass keeps only at 255 and discards below, as a cut-out mask holds it: folded as the share of
    /// kept texels, which [`finished`] sets to 255 or 0 as a level is stored.
    Cut,
}

/// The rules of an image's four channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rules {
    /// Red's, green's, blue's and alpha's.
    pub channels: [Rule; 4],
}

/// A DDS file as a small picture: its smallest level at least `side` texels on its shorter side, or, where the file holds
/// no level under twice that, one [`reduced`] from it, colour in the light its format stores.
pub fn small(dds: &[u8], side: u32) -> Result<Image, Refusal> {
    small_read(&Header::read(dds)?, side, |range| dds.get(range))
}

/// [`small`] of a file whose header is read, its bytes through `fetch`, which is asked for the one level it decodes.
pub fn small_read<B: AsRef<[u8]>>(header: &Header, side: u32, fetch: impl FnOnce(Range<usize>) -> Option<B>) -> Result<Image, Refusal> {
    let mip = header.smallest_at_least(side);
    let range = header.range_of(mip)?;
    let bytes = fetch(range.clone()).ok_or(Refusal::Unfetched(range))?;
    let (width, height) = header.size_of(mip);
    let below = halvings(width, height, side).min(SUMMED);
    if below == 0 {
        return crate::decode_level(header, mip, bytes.as_ref());
    }
    let image = reduced(header.format, width, height, bytes.as_ref(), &picture_rules(header.is_srgb()), below, lent().0)?;
    Ok(down_to(image, header.is_srgb(), side))
}

// The furthest level whose every texel, an odd side's last among them, is a sum of bytes an `f32` holds exactly.
const SUMMED: u32 = 7;

fn halvings(width: u32, height: u32, side: u32) -> u32 {
    let (mut shorter, mut count) = (width.min(height), 0);
    while shorter >= side.saturating_mul(2).max(2) {
        shorter /= 2;
        count += 1;
    }
    count
}

/// `image` halved until its shorter side is under twice `side`, colour in linear light where `srgb` and as stored
/// otherwise, alpha as stored; as it is where it is already that small.
pub fn down_to(image: Image, srgb: bool, side: u32) -> Image {
    let count = halvings(image.width, image.height, side) + 1;
    chain(image.view(), &picture_rules(srgb), count).pop().unwrap_or(image)
}

/// The rules a picture is halved by: colour in linear light where `srgb` and as stored otherwise, alpha as stored.
pub fn picture_rules(srgb: bool) -> Rules {
    let colour = if srgb { Rule::Linear } else { Rule::Average };
    Rules { channels: [colour, colour, colour, Rule::Average] }
}

/// A DDS file's look at [`small`]'s size, its byte ranges read through `fetch`: the smallest level at least `side`
/// texels on its shorter side, or, where the file holds no level under twice that, block rows and columns spread evenly
/// over the level, so a chainless 8192² one reads megabytes, not all of it. Coarser than [`small`].
pub fn glance(header: &Header, side: u32, mut fetch: impl FnMut(Range<usize>) -> Option<Vec<u8>>) -> Result<Image, Refusal> {
    let mip = header.smallest_at_least(side);
    let (width, height) = header.size_of(mip);
    let stride = (width.min(height) / side.max(1)).max(1);
    if stride < 2 {
        return small_read(header, side, fetch);
    }
    let (row_height, _) = header.format.row_of(width);
    let across = header.sample_within(mip, 1, width / stride)?.columns;
    let sample = header.sample_within(mip, height.div_ceil(row_height.max(1)) / across.max(1), width / stride)?;
    // Grown as the bytes come: what a header claims is not room to make.
    let mut bytes = Vec::new();
    for range in &sample.ranges {
        bytes.extend(fetch(range.clone()).ok_or_else(|| Refusal::Unfetched(range.clone()))?);
    }
    crate::decode_sample(header, &sample, &bytes)
}

/// The levels below `top`, each half the one above, until `count` levels in all, `top` counted; each [`finished`], a
/// [`Rule::Cut`] channel folded from the shares of the level above, `top`'s read as shares.
pub fn chain(top: View, rules: &Rules, count: u32) -> Vec<Image> {
    let cuts = rules.channels.contains(&Rule::Cut);
    let (mut levels, mut shares): (Vec<Image>, Vec<Image>) = (Vec::new(), Vec::new());
    let covered: [f32; 4] = std::array::from_fn(|c| match rules.channels[c] {
        Rule::Coverage(threshold) => share_at_least(top, c, threshold),
        _ => 0.0,
    });
    for _ in 1..count {
        let above = if cuts { shares.last() } else { levels.last() }.map_or(top, Image::view);
        if above.width == 1 && above.height == 1 {
            break;
        }
        let mut next = halve(above, rules);
        for (c, rule) in rules.channels.iter().enumerate() {
            if let Rule::Coverage(threshold) = rule {
                keep_coverage(&mut next, c, *threshold, covered[c]);
            }
        }
        if cuts {
            shares.push(next.clone());
            finished(&mut next, rules, 0, 0);
        }
        levels.push(next);
    }
    levels
}

/// The texels `rect` covers of the level below `above`, each folded from the texels of `above` it halves and
/// [`finished`]; a coverage channel scaled so as many of them pass its test as of the texels they fold.
pub fn halved(above: View, rules: &Rules, rect: Rect) -> Image {
    let rgba = folded(above, rules, rect);
    let mut made = Image { width: rect.width, height: rect.height, rgba };
    for (c, rule) in rules.channels.iter().enumerate() {
        if let Rule::Coverage(threshold) = rule {
            keep_coverage(&mut made, c, *threshold, share_folded(above, rect, c, *threshold));
        }
    }
    finished(&mut made, rules, rect.x, rect.y);
    made
}

fn share_folded(above: View, rect: Rect, c: usize, threshold: u8) -> f32 {
    let (mut passing, mut total) = (0usize, 0usize);
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            let (texels, count) = footprint(above, x as usize, y as usize);
            passing += texels[..count].iter().filter(|t| t[c] >= threshold).count();
            total += count;
        }
    }
    passing as f32 / total.max(1) as f32
}

fn halve(above: View, rules: &Rules) -> Image {
    let (width, height) = ((above.width / 2).max(1), (above.height / 2).max(1));
    Image { width, height, rgba: folded(above, rules, Rect { x: 0, y: 0, width, height }) }
}

fn folded(above: View, rules: &Rules, rect: Rect) -> Vec<u8> {
    let (first, width, side) = (rect.x as usize, rect.width as usize, above.width as usize);
    let fold = Fold::new(rules);
    let mut rgba = vec![0u8; width * rect.height as usize * 4];
    // How many texels of a side fold two by two, rather than an odd side's last three or a side of one.
    let paired = |side: usize| if side > 1 && !side.is_multiple_of(2) { side / 2 - 1 } else { side / 2 };
    by_rows(&mut rgba, width, |row, out| {
        let (y, out) = (rect.y as usize + row, out.as_chunks_mut::<4>().0);
        let square = if y < paired(above.height as usize) { paired(side).saturating_sub(first).min(width) } else { 0 };
        if square > 0 {
            let line = |y: usize| &above.rgba[(y * side + 2 * first) * 4..][..square * 8];
            fold.squares(line(2 * y), line(2 * y + 1), &mut out[..square]);
        }
        for (x, out) in out.iter_mut().enumerate().skip(square) {
            let (texels, count) = footprint(above, first + x, y);
            *out = fold.texel(&texels[..count]);
        }
    });
    rgba
}

// Waking rayon's pool costs about 200 µs once it idles, and a texel folds in 4 to 20 ns: a small level is made on the
// caller's thread, which would otherwise wake every thread of the global pool.
const SHARED_FROM: usize = 1 << 14;

const BAND: usize = 1 << 13;

fn by_rows(rgba: &mut [u8], width: usize, work: impl Fn(usize, &mut [u8]) + Sync) {
    if rgba.is_empty() {
        return;
    }
    let (runner, tall) = (if rgba.len() / 4 < SHARED_FROM { &InTurn } else { lent().0 }, (BAND / width).max(1));
    each(runner, rgba.chunks_mut(width * tall * 4).enumerate(), || (), |(), (band, rows)| {
        rows.chunks_mut(width * 4).enumerate().for_each(|(row, out)| work(band * tall + row, out));
    });
}

fn counted(rgba: &[u8], c: usize) -> [usize; 256] {
    let total = Mutex::new([0usize; 256]);
    let runner = if rgba.len() / 4 < SHARED_FROM { &InTurn } else { lent().0 };
    each(runner, rgba.chunks(BAND * 16), || (), |(), band| {
        let mut counts = [0u32; 256];
        band.as_chunks::<4>().0.iter().for_each(|texel| counts[usize::from(texel[c])] += 1);
        let mut total = total.lock().expect("no count panics");
        total.iter_mut().zip(counts).for_each(|(all, one)| *all += one as usize);
    });
    total.into_inner().expect("no count panics")
}

// A texel's bit hangs on its place alone, so a level built in pieces (`halved`) is the level built whole. A level folded
// from these bits rather than their shares snaps every share to a quarter, the matrix's quadrants lining up.
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// Every [`Rule::Cut`] channel of `image`, a level's texels from `x`, `y` on, set from the share it holds to 255 where
/// that passes a 4×4 ordered dither's threshold at the texel's place, else 0: a region keeps its share to a sixteenth,
/// all kept or all cut stays so.
pub fn finished(image: &mut Image, rules: &Rules, x: u32, y: u32) {
    let cuts: Vec<usize> = (0..4).filter(|&c| rules.channels[c] == Rule::Cut).collect();
    if cuts.is_empty() {
        return;
    }
    let width = image.width as usize;
    by_rows(&mut image.rgba, width, |row, line| {
        let bayer = &BAYER[(y as usize + row) % 4];
        for (column, texel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let threshold = (2 * bayer[(x as usize + column) % 4] as u32 + 1) * 255;
            for &c in &cuts {
                texel[c] = if 32 * texel[c] as u32 > threshold { 255 } else { 0 };
            }
        }
    });
}

/// Rules made ready to fold texels.
#[derive(Debug, Clone, Copy)]
pub struct Fold {
    rules: Rules,
    linear: [bool; 4],
    normals: Option<(usize, usize)>,
    shows: Option<usize>,
    light: [f32; 256],
}

impl Fold {
    /// What each channel of `rules` needs, looked up once for every texel folded after.
    pub fn new(rules: &Rules) -> Self {
        let shows = rules.channels.iter().position(|&rule| rule == Rule::Opacity);
        let linear = rules.channels.map(|rule| rule == Rule::Linear);
        Self { rules: *rules, linear, normals: normal_pair(rules), shows, light: std::array::from_fn(|b| light::decode(b as u8, true)) }
    }

    /// One texel of a level below, folded from `samples`, the texels above it.
    pub fn texel(&self, samples: &[[u8; 4]]) -> [u8; 4] {
        self.folded(samples)
    }

    /// One row of a level below: each texel of `out` folded from `above`, whole rows of texels `width` wide, `side` of them
    /// across and the last from every one left, as [`Fold::texel`] folds the same samples row by row.
    pub fn row(&self, above: &[u8], width: usize, side: usize, out: &mut [u8]) {
        let out = out.as_chunks_mut::<4>().0;
        let last = out.len() - 1;
        let lines = || above.chunks_exact(width * 4).map(|line| line.as_chunks::<4>().0);
        let across = |x: usize| x * side..if x == last { width } else { (x + 1) * side };
        if side == 2 && lines().len() == 2 && out.len() == width / 2 {
            let whole = if width.is_multiple_of(2) { out.len() } else { last };
            let (top, under) = above.split_at(width * 4);
            self.squares(&top[..whole * 8], &under[..whole * 8], &mut out[..whole]);
            if whole == last {
                let samples: Vec<[u8; 4]> = lines().flat_map(|line| line[across(last)].iter().copied()).collect();
                out[last] = self.texel(&samples);
            }
            return;
        }
        if self.normals.is_some() || self.rules.channels.contains(&Rule::Majority) || lines().len() * across(last).len().max(side) > EXACT {
            let mut samples = Vec::with_capacity(lines().len() * across(last).len().max(side.min(width)));
            for (x, texel) in out.iter_mut().enumerate() {
                samples.clear();
                lines().for_each(|line| samples.extend_from_slice(&line[across(x)]));
                *texel = self.texel(&samples);
            }
            return;
        }
        // A line at a time over the whole row: a processor adds to several texels' sums at once, and to one's in turn.
        let values = self.linear.map(|linear| if linear { &self.light } else { &AS_STORED });
        let mut sums = vec![Sum::default(); out.len()];
        for line in lines() {
            for (x, sum) in sums.iter_mut().enumerate() {
                let samples = &line[across(x)];
                *sum = if let Some(shows) = self.shows { sum.with_shown(samples, values, shows) } else { sum.with(samples, values) };
            }
        }
        let encoder = light::Encoder::new();
        for (x, (texel, sum)) in out.iter_mut().zip(&sums).enumerate() {
            let count = (lines().len() * across(x).len()) as f32;
            *texel = std::array::from_fn(|c| {
                let shown = sum.weight > 0.0 && matches!(self.rules.channels[c], Rule::Linear | Rule::Average);
                let mean = if shown { sum.shown[c] / sum.weight } else { sum.whole[c] / count };
                if self.linear[c] { encoder.byte(mean.clamp(0.0, 1.0)) } else { (mean + 0.5) as u8 }
            });
        }
    }

    #[inline(always)]
    fn folded(&self, samples: &[[u8; 4]]) -> [u8; 4] {
        let (mut whole, mut lit, mut shown, mut weight) = ([0u32; 4], [0.0f32; 4], [0.0f32; 4], 0.0f32);
        for s in samples {
            let w = self.shows.map_or(0.0, |a| s[a] as f32);
            weight += w;
            for c in 0..4 {
                let v = if self.linear[c] { self.light[s[c] as usize] } else { s[c] as f32 };
                whole[c] += s[c] as u32;
                lit[c] += v;
                shown[c] += v * w;
            }
        }
        let count = samples.len() as f32;
        let mut out = [0u8; 4];
        for (c, value) in out.iter_mut().enumerate() {
            *value = match self.rules.channels[c] {
                Rule::Majority => majority(samples, c),
                Rule::Normal if self.normals.is_some() => 0,
                Rule::Linear if weight > 0.0 => light::encode(shown[c] / weight, true),
                Rule::Average if weight > 0.0 => (shown[c] / weight + 0.5) as u8,
                Rule::Linear => light::encode(lit[c] / count, true),
                Rule::Average | Rule::Normal | Rule::Coverage(_) | Rule::Opacity | Rule::Cut => ((whole[c] as f32 / count) + 0.5) as u8,
            };
        }
        if let Some((a, b)) = self.normals {
            let (x, y) = normal(samples, a, b);
            out[a] = x;
            out[b] = y;
        }
        out
    }
}

#[derive(Clone, Copy, Default)]
struct Sum {
    whole: [f32; 4],
    shown: [f32; 4],
    weight: f32,
}

impl Sum {
    #[inline(always)]
    fn with(mut self, samples: &[[u8; 4]], values: [&[f32; 256]; 4]) -> Self {
        for s in samples {
            self.whole = std::array::from_fn(|c| self.whole[c] + values[c][usize::from(s[c])]);
        }
        self
    }

    #[inline(always)]
    fn with_shown(mut self, samples: &[[u8; 4]], values: [&[f32; 256]; 4], shows: usize) -> Self {
        for s in samples {
            let share = f32::from(s[shows]);
            let value: [f32; 4] = std::array::from_fn(|c| values[c][usize::from(s[c])]);
            self.whole = std::array::from_fn(|c| self.whole[c] + value[c]);
            self.shown = std::array::from_fn(|c| self.shown[c] + value[c] * share);
            self.weight += share;
        }
        self
    }
}

// As many bytes as an `f32` adds with no rounding: 65,536 of 255 are under 2^24.
const EXACT: usize = 1 << 16;

static AS_STORED: [f32; 256] = {
    let mut out = [0.0; 256];
    let mut byte = 0;
    while byte < 256 {
        out[byte] = byte as f32;
        byte += 1;
    }
    out
};

fn footprint(above: View, x: usize, y: usize) -> ([[u8; 4]; 9], usize) {
    let span = |at: usize, side: usize| match side {
        1 => 0..1,
        _ if at + 1 == side / 2 => 2 * at..side,
        _ => 2 * at..(2 * at + 2).min(side),
    };
    let width = above.width as usize;
    let xs = span(x, width);
    let mut samples = [[0u8; 4]; 9];
    let mut count = 0;
    for sy in span(y, above.height as usize) {
        for texel in above.rgba[(sy * width + xs.start) * 4..(sy * width + xs.end) * 4].as_chunks::<4>().0 {
            samples[count] = [texel[0], texel[1], texel[2], texel[3]];
            count += 1;
        }
    }
    (samples, count)
}

fn normal_pair(rules: &Rules) -> Option<(usize, usize)> {
    let mut axes = (0..4).filter(|&c| rules.channels[c] == Rule::Normal);
    Some((axes.next()?, axes.next()?))
}

fn majority(samples: &[[u8; 4]], c: usize) -> u8 {
    if samples.len() <= 16 {
        let mut best = (samples[0][c], 0);
        for s in samples {
            let count = samples.iter().filter(|o| o[c] == s[c]).count();
            if count > best.1 {
                best = (s[c], count);
            }
        }
        return best.0;
    }
    let mut counts = [0u32; 256];
    for s in samples {
        counts[s[c] as usize] += 1;
    }
    let most = counts.iter().copied().max().unwrap_or(0);
    samples.iter().map(|s| s[c]).find(|&v| counts[v as usize] == most).unwrap_or(0)
}

fn normal(samples: &[[u8; 4]], a: usize, b: usize) -> (u8, u8) {
    let mut sum = [0.0f32; 3];
    for s in samples {
        let [x, y, z] = crate::normals::unpacked(s[a] as f32 / 255.0, s[b] as f32 / 255.0);
        sum = [sum[0] + x, sum[1] + y, sum[2] + z];
    }
    facing(sum)
}

fn facing(sum: [f32; 3]) -> (u8, u8) {
    let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
    if length == 0.0 {
        return (128, 128);
    }
    let unit = |v: f32| (((v / length + 1.0) * 0.5 * 255.0) + 0.5).clamp(0.0, 255.0) as u8;
    (unit(sum[0]), unit(sum[1]))
}

fn share_at_least(image: View, c: usize, threshold: u8) -> f32 {
    let total = image.rgba.len() / 4;
    counted(image.rgba, c)[usize::from(threshold)..].iter().sum::<usize>() as f32 / total as f32
}

fn keep_coverage(image: &mut Image, c: usize, threshold: u8, share: f32) {
    let total = image.rgba.len() / 4;
    let wanted = ((share * total as f32).round() as usize).min(total);
    let counts = counted(&image.rgba, c);
    let largest = |rank: usize| {
        let mut seen = 0;
        (0..256).rev().find(|&v| {
            seen += counts[v];
            seen >= rank
        })
    };
    let scale = if wanted == 0 {
        let top = largest(1).unwrap_or(0) as f32;
        if top < threshold as f32 { 1.0 } else { (threshold as f32 - 1.0).max(0.0) / top }
    } else {
        threshold as f32 / largest(wanted).unwrap_or(1).max(1) as f32
    };
    let scaled: [u8; 256] = std::array::from_fn(|value| (value as f32 * scale + 0.5).clamp(0.0, 255.0) as u8);
    by_rows(&mut image.rgba, image.width as usize, |_, row| row.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[c] = scaled[usize::from(p[c])]));
}

#[cfg(test)]
mod tests;
