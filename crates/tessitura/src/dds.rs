// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The DDS container: what format, how big, and where each mip starts.
//!
//! A 2D surface with a mip chain, a cube map's six of them, or an array's layers one by one. Of a volume the first slice
//! of each level is read, and [`Header::depth`] says there are more.
//!
//! # The header comes apart from the pixels on purpose
//!
//! [`Header`] parses from the first 148 bytes and can then say where any mip
//! lives. That matters more than it sounds: a caller wanting a 32² mip finds it last in the
//! chain, and reading the whole file to reach it means 22 MB of I/O for a kilobyte of answer.
//!
//! So a caller holding a file reads the header, asks for [`Header::range_of`],
//! seeks, and reads that. A caller holding the whole thing in memory already
//! uses [`Dds`], which is the same thing with the bytes attached.

use std::ops::Range;

use crate::{Format, Refusal, Stated};

/// Bytes of DDS header before the pixel data, without the DX10 extension.
const HEADER: usize = 128;
/// With it.
const HEADER_DX10: usize = 148;
/// `D3D11_RESOURCE_MISC_TEXTURECUBE`, in the DX10 extension's misc flags.
const CUBE_FLAG: u32 = 0x4;
/// `DDSCAPS2_CUBEMAP` and all six of its face bits, in a pre-DX10 header's caps2.
const CUBE_FACES: u32 = 0xfe00;

/// `DDSCAPS2_VOLUME`, in a pre-DX10 header's caps2.
const VOLUME: u32 = 0x20_0000;
/// `D3D10_RESOURCE_DIMENSION_TEXTURE3D`, in the DX10 extension.
const THREE_DIMENSIONS: u32 = 4;

// DDPF_BUMPDUDV: D3DFMT_V8U8 has A8L8's width and red, its bytes signed, and D3DFMT_V16U16 has G16R16's.
const SIGNED_PIXELS: u32 = 0x8_0000;

// Far past any texture a GPU makes, and small enough that no size counted from two of them overflows.
const SIDE: u32 = 1 << 20;

/// The bytes [`Header::read`] needs of any file: its header, with a DX10 extension where it has one.
pub const HEAD: usize = HEADER_DX10;

/// The surfaces a texture is made of: one, or a cube map's six faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Faces {
    /// One, or an array's layer.
    #[default]
    One,
    /// Six: +X, -X, +Y, -Y, +Z and -Z.
    Cube,
}

impl Faces {
    /// How many surfaces it is.
    pub fn count(self) -> u32 {
        match self {
            Faces::One => 1,
            Faces::Cube => 6,
        }
    }

    /// The faces `count` surfaces make; none for a count no texture has.
    pub fn of(count: u32) -> Option<Faces> {
        match count {
            1 => Some(Faces::One),
            6 => Some(Faces::Cube),
            _ => None,
        }
    }
}

/// What a DDS header says, without any of its pixels.
///
/// Enough to decide which mip to want and where it is. The first 148 bytes of a
/// file are enough to build one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// Where the pixel data begins — 128, or 148 with a DX10 extension.
    pub data_at: usize,
    /// The format its pixels are stored in.
    pub format: Format,
    /// The DXGI number the file states, verbatim where it has a DX10 extension;
    /// for a pre-DX10 file, the one its class is written as. Kept because the
    /// number is finer than [`Format`]: a texture copied out and written again
    /// keeps the format it had.
    pub dxgi: u32,
    /// Its top level's width in texels.
    pub width: u32,
    /// Its top level's height.
    pub height: u32,
    /// At least 1. A file claiming none still has its top surface.
    pub mips: u32,
    /// A cube map's six, one after another in the file, or one.
    pub faces: Faces,
    /// How many slices deep its top level is: 1 for anything but a volume, only the first slice of whose levels is read.
    pub depth: u32,
    /// How many textures an array holds, one whole chain after another, an array of cubes six for each: 1 for anything
    /// else, and for an array claiming more levels than its size has, as its layers cannot be placed.
    pub layers: u32,
    srgb: bool,
}

/// Where to read a representative slice of a surface from, and what shape it
/// makes once the pieces are laid end to end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    /// Contiguous byte ranges, in order. Concatenating them is the image.
    pub ranges: Vec<Range<usize>>,
    /// The width of the image they make.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// Take one addressable unit in every `columns` along each row.
    ///
    /// 1 is the whole row. Above that, [`narrow`] lifts every Nth block out of
    /// the bytes that were read and the result is a surface `width` wide of the
    /// same format — so the *decode*, which is the expensive half, shrinks by
    /// the same factor. Reading is unaffected: a row is contiguous and pulling
    /// half of it costs the same seek as pulling all of it.
    ///
    /// [`narrow`]: Self::narrow
    pub columns: u32,
}

impl Sample {
    /// Every Nth unit of each row, as one buffer the decoder can read.
    ///
    /// A no-op at `columns == 1`, which is the whole-width case.
    pub fn narrow<'a>(&self, format: crate::Format, bytes: &'a [u8]) -> std::borrow::Cow<'a, [u8]> {
        // Borrowed on the common path. A sample of a surface already narrower
        // than what was asked for needs nothing done to it, and copying a few
        // megabytes to hand back what was passed in is a cost with no result.
        if self.columns <= 1 {
            return std::borrow::Cow::Borrowed(bytes);
        }
        let (_, unit_bytes) = format.unit();
        let stride = unit_bytes * self.columns as usize;

        let mut out = Vec::with_capacity(bytes.len() / self.columns as usize + unit_bytes);
        let mut row_at = 0usize;
        for range in &self.ranges {
            let end = (row_at + range.len()).min(bytes.len());
            let row = &bytes[row_at.min(end)..end];
            row_at += range.len();

            let mut at = 0usize;
            while at + unit_bytes <= row.len() {
                out.extend_from_slice(&row[at..at + unit_bytes]);
                at += stride;
            }
        }
        std::borrow::Cow::Owned(out)
    }

    /// The ranges with the adjacent ones joined, in order.
    ///
    /// A sample of every row is a list of ranges that touch, and a caller that
    /// seeks to each pays a syscall pair per row for bytes it could have read
    /// in one -- 64 of them for a surface already small enough to want whole.
    pub fn runs(&self) -> Vec<Range<usize>> {
        let mut out: Vec<Range<usize>> = Vec::with_capacity(self.ranges.len());
        for range in &self.ranges {
            match out.last_mut() {
                Some(last) if last.end == range.start => last.end = range.end,
                _ => out.push(range.clone()),
            }
        }
        out
    }

    /// Bytes the whole sample occupies.
    pub fn len(&self) -> usize {
        self.ranges.iter().map(|r| r.len()).sum()
    }

    /// Whether it reads nothing.
    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }
}

/// A whole DDS file: its header, and the bytes to read a mip out of.
#[derive(Debug, Clone, Copy)]
pub struct Dds<'a> {
    bytes: &'a [u8],
    /// What the file says of itself.
    pub header: Header,
}

impl Header {
    /// The header at the start of `bytes`, whose first [`HEAD`] are enough; what lies past it is not looked at.
    pub fn read(bytes: &[u8]) -> Result<Self, Refusal> {
        if bytes.len() < HEADER || &bytes[0..4] != b"DDS " {
            return Err(Refusal::NotDds);
        }

        let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let height = u32_at(12);
        let width = u32_at(16);
        // The flag that says the count is meaningful is routinely wrong, so the
        // count is clamped by what the dimensions can actually support instead.
        let claimed = u32_at(28).max(1);

        let fourcc = &bytes[84..88];
        let (format, dxgi, data_at, srgb) = if fourcc == b"DX10" {
            if bytes.len() < HEADER_DX10 {
                return Err(Refusal::NotDds);
            }
            let dxgi = u32_at(128);
            (
                Format::from_dxgi(dxgi).ok_or(Refusal::Format(Stated::Dxgi(dxgi)))?,
                dxgi,
                HEADER_DX10,
                Format::is_srgb(dxgi),
            )
        } else {
            let code = [fourcc[0], fourcc[1], fourcc[2], fourcc[3]];
            let signed = u32_at(80) & SIGNED_PIXELS != 0;
            let format = match Format::from_fourcc(fourcc, u32_at(88), u32_at(92)) {
                Some(Format::Rg8) if signed => None,
                Some(Format::Rg16) if signed => Some(Format::Rg16Snorm),
                read => read,
            };
            let format = format.ok_or(Refusal::Format(Stated::FourCc(code)))?;
            (
                format,
                format.dxgi(false),
                HEADER,
                // A pre-DX10 header has nowhere to say so. It is read as
                // linear, as any untagged file is.
                false,
            )
        };

        if width == 0 || height == 0 {
            return Err(Refusal::Empty);
        }
        if width.max(height) > SIDE {
            return Err(Refusal::Side(width.max(height)));
        }

        let (volume, array, flagged) = match data_at {
            HEADER_DX10 => (u32_at(132) == THREE_DIMENSIONS, u32_at(140).max(1), u32_at(136) & CUBE_FLAG != 0),
            _ => (u32_at(112) & VOLUME != 0, 1, u32_at(112) & CUBE_FACES == CUBE_FACES),
        };
        let depth = if volume { u32_at(24).max(1) } else { 1 };
        if depth > SIDE {
            return Err(Refusal::Side(depth));
        }

        let mips = claimed.min(full_chain(width.max(depth), height));
        // A surface's levels are laid out as the file claims them, so a claim past its size leaves every surface but the
        // first where no stride of the levels read finds it; and D3D12 views no cube of faces that are not square.
        let (placed, cube) = (!volume && claimed == mips, flagged && width == height);
        let faces = if placed && cube && array == 1 { Faces::Cube } else { Faces::One };
        let layers = match array {
            2.. if placed => array.saturating_mul(if cube { 6 } else { 1 }),
            _ => 1,
        };
        Ok(Self {
            data_at,
            format,
            dxgi,
            width,
            height,
            mips,
            faces,
            depth,
            layers,
            srgb,
        })
    }

    /// The header of the file [`write_dds`](crate::write_dds) makes of `mips` levels in DXGI `dxgi`.
    pub fn written(dxgi: u32, width: u32, height: u32, mips: u32) -> Result<Self, Refusal> {
        let format = Format::from_dxgi(dxgi).ok_or(Refusal::Format(Stated::Dxgi(dxgi)))?;
        if width.max(height) > SIDE {
            return Err(Refusal::Side(width.max(height)));
        }
        Self::read(&head(format, dxgi, width, height, mips))
    }

    /// Whether the file claims its values are gamma-encoded, as [`Format::is_srgb`] says of its format.
    pub fn is_srgb(&self) -> bool {
        self.srgb
    }

    /// The width and height of level `mip`.
    pub fn size_of(&self, mip: u32) -> (u32, u32) {
        ((self.width >> mip).max(1), (self.height >> mip).max(1))
    }

    /// How many levels its size allows, down to 1×1: what a full chain holds.
    pub fn full_chain(&self) -> u32 {
        full_chain(self.width.max(self.depth), self.height)
    }

    /// Where one mip sits in the file, the first slice of it in a volume.
    ///
    /// The caller may then read exactly that, a few hundred bytes for a small mip of a file that runs to 22 MB.
    pub fn range_of(&self, mip: u32) -> Result<Range<usize>, Refusal> {
        if mip >= self.mips {
            return Err(Refusal::NoSuchMip {
                mip,
                mips: self.mips,
            });
        }

        let at = (0..mip).fold(self.data_at, |at, level| at.saturating_add(self.level_bytes(level)));
        let (width, height) = self.size_of(mip);
        Ok(at..at.saturating_add(self.format.bytes_for(width, height)))
    }

    /// Where one mip of surface `face` sits in the file, the surfaces laid end to end, each with its whole chain: a cube's
    /// face, or an array's layer.
    pub fn face_range_of(&self, face: u32, mip: u32) -> Result<Range<usize>, Refusal> {
        if face >= self.surfaces() {
            return Err(Refusal::NoSuchSurface { surface: face, surfaces: self.surfaces() });
        }
        let first = self.range_of(mip)?;
        let past = (0..self.mips).fold(0usize, |past, level| past.saturating_add(self.level_bytes(level))).saturating_mul(face as usize);
        Ok(first.start.saturating_add(past)..first.end.saturating_add(past))
    }

    /// How many surfaces the file holds, each with its whole chain: a cube's faces, or an array's layers.
    pub fn surfaces(&self) -> u32 {
        self.faces.count().max(self.layers)
    }

    fn level_bytes(&self, mip: u32) -> usize {
        let (width, height) = self.size_of(mip);
        self.format.bytes_for(width, height).saturating_mul((self.depth >> mip).max(1) as usize)
    }

    /// A sample no wider than `at_most` pixels, as well as no taller.
    ///
    /// The width is what the decode costs: sampling 32 rows of a 4096-wide
    /// surface to make a 128px thumbnail decodes half a million pixels and
    /// averages away thirty-one columns in every thirty-two. Asking for the
    /// width up front decodes sixteen thousand instead.
    pub fn sample_within(&self, mip: u32, rows: u32, at_most: u32) -> Result<Sample, Refusal> {
        let mut sample = self.sample(mip, rows)?;
        let (unit_width, _) = self.format.unit();

        // In units, because a block is the narrowest thing that can be lifted
        // out on its own.
        let units = sample.width.div_ceil(unit_width).max(1);
        let wanted = at_most.div_ceil(unit_width).max(1);
        if units > wanted {
            sample.columns = units / wanted;
            sample.width = units.div_ceil(sample.columns) * unit_width;
        }
        Ok(sample)
    }

    /// A cheap, representative slice of one mip.
    ///
    /// The mip chain is the obvious way to get a small version, and many files
    /// ship a single surface with no chain at all, 4096² or 8192² of it.
    ///
    /// So it samples instead. A block format stores each 4×4 independently, so
    /// whole *rows of blocks* lifted out and stacked are a valid surface of
    /// their own — and rows are contiguous, so each is one read rather than a
    /// scatter. Spread evenly, they see the whole texture rather than a corner
    /// of it.
    pub fn sample(&self, mip: u32, rows: u32) -> Result<Sample, Refusal> {
        let whole = self.range_of(mip)?;
        let (width, height) = self.size_of(mip);
        let (row_height, row_bytes) = self.format.row_of(width);
        let total = height.div_ceil(row_height).max(1);

        let rows = rows.clamp(1, total);
        let ranges: Vec<Range<usize>> = (0..rows)
            .map(|i| {
                // Spread across the surface rather than taken from the top: a
                // picture is seldom uniform, and the first rows of one
                // are as often empty margin as anything.
                let row = (i as u64 * total as u64 / rows as u64) as usize;
                let at = whole.start + row * row_bytes;
                at..at + row_bytes
            })
            .collect();

        Ok(Sample {
            ranges,
            width,
            height: rows * row_height,
            columns: 1,
        })
    }

    /// The smallest mip at least `least` pixels on its shorter side.
    ///
    /// A small picture wants a handful of blocks, not a 4096² surface: the
    /// statistics that decide what a texture is for are stable well below the
    /// size anyone would look at, and a mip chain means the small version is
    /// already in the file.
    pub fn smallest_at_least(&self, least: u32) -> u32 {
        smallest_at_least(self.width, self.height, self.mips, least)
    }

    /// The largest mip neither side of which is past `side`, or [`Self::mips`] where none is.
    pub fn largest_within(&self, side: u32) -> u32 {
        (0..self.mips).find(|&mip| self.size_of(mip).0.max(self.size_of(mip).1) <= side).unwrap_or(self.mips)
    }
}

impl<'a> Dds<'a> {
    /// The file in `bytes`. Only its header is checked: a level the file ends before is refused as it is asked for.
    pub fn read(bytes: &'a [u8]) -> Result<Self, Refusal> {
        Ok(Self {
            bytes,
            header: Header::read(bytes)?,
        })
    }

    /// The format its pixels are stored in.
    pub fn format(&self) -> Format {
        self.header.format
    }

    /// The DXGI number the file states. See [`Header::dxgi`].
    pub fn dxgi(&self) -> u32 {
        self.header.dxgi
    }

    /// Its top level's width in texels.
    pub fn width(&self) -> u32 {
        self.header.width
    }

    /// Its top level's height.
    pub fn height(&self) -> u32 {
        self.header.height
    }

    /// How many levels it holds, at least one.
    pub fn mips(&self) -> u32 {
        self.header.mips
    }

    /// Whether it says its values are gamma-encoded. See [`Header::is_srgb`].
    pub fn is_srgb(&self) -> bool {
        self.header.is_srgb()
    }

    /// The width and height of level `mip`.
    pub fn size_of(&self, mip: u32) -> (u32, u32) {
        self.header.size_of(mip)
    }

    /// The smallest mip at least `least` pixels on its shorter side. See [`Header::smallest_at_least`].
    pub fn smallest_at_least(&self, least: u32) -> u32 {
        self.header.smallest_at_least(least)
    }

    /// The bytes of one mip, or nothing when the file is shorter than it claims.
    ///
    /// Truncated DDS files are common enough — an interrupted
    /// download leaves one — that this returns rather than panicking on a slice.
    pub fn level(&self, mip: u32) -> Result<&'a [u8], Refusal> {
        self.face_level(0, mip)
    }

    /// The bytes of one mip of a cube's face or an array's layer `face`, or nothing when the file is shorter than it claims.
    pub fn face_level(&self, face: u32, mip: u32) -> Result<&'a [u8], Refusal> {
        let range = self.header.face_range_of(face, mip)?;
        let wanted = range.end;
        self.bytes.get(range).ok_or(Refusal::Truncated {
            wanted,
            found: self.bytes.len(),
        })
    }
}

/// Which of a `width` by `height` surface's `levels` levels is the smallest at least `least` pixels on its shorter
/// side, the first where none is.
pub fn smallest_at_least(width: u32, height: u32, levels: u32, least: u32) -> u32 {
    let shorter = width.min(height);
    (0..levels.min(32)).rev().find(|&mip| (shorter >> mip).max(1) >= least).unwrap_or(0)
}

/// How many mips a surface of this size can have, down to 1×1: what a full chain holds.
pub fn full_chain(width: u32, height: u32) -> u32 {
    32 - width.max(height).leading_zeros()
}

/// A DDS around surfaces already stored in DXGI `dxgi`: a DX10 header and the bytes, nothing re-encoded. `mips` is one slice a mip, tightly packed, largest
/// first, as `Format::bytes_for` counts them; a mip whose size does not match is refused, because a header that
/// disagrees with its pixels is a file every reader decodes into noise.
pub fn write(dxgi: u32, width: u32, height: u32, mips: &[&[u8]]) -> Result<Vec<u8>, Refusal> {
    let format = Format::from_dxgi(dxgi).ok_or(Refusal::Format(Stated::Dxgi(dxgi)))?;
    if mips.is_empty() || width == 0 || height == 0 {
        return Err(Refusal::Empty);
    }
    let size_of = |mip: u32| ((width >> mip).max(1), (height >> mip).max(1));
    for (mip, bytes) in mips.iter().enumerate() {
        let (w, h) = size_of(mip as u32);
        if bytes.len() != format.bytes_for(w, h) {
            return Err(Refusal::Truncated { wanted: format.bytes_for(w, h), found: bytes.len() });
        }
    }

    let mut out = head(format, dxgi, width, height, mips.len() as u32);
    out.reserve(mips.iter().map(|m| m.len()).sum::<usize>());
    for one in mips {
        out.extend_from_slice(one);
    }
    Ok(out)
}

fn head(format: Format, dxgi: u32, width: u32, height: u32, mips: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_DX10);
    let word = |out: &mut Vec<u8>, value: u32| out.extend_from_slice(&value.to_le_bytes());

    out.extend_from_slice(b"DDS ");
    word(&mut out, 124);
    // Caps, height, width, pixel format, and the two a mip chain adds: the count, and the size of the first surface.
    word(&mut out, 0x1 | 0x2 | 0x4 | 0x1000 | 0x20000 | 0x80000);
    word(&mut out, height);
    word(&mut out, width);
    word(&mut out, format.bytes_for(width, height) as u32);
    word(&mut out, 0);
    word(&mut out, mips);
    for _ in 0..11 {
        word(&mut out, 0);
    }
    // The pixel format: `DX10`, so the DXGI number below says what this is rather than a fourcc guessing at it.
    word(&mut out, 32);
    word(&mut out, 0x4);
    out.extend_from_slice(b"DX10");
    for _ in 0..5 {
        word(&mut out, 0);
    }
    word(&mut out, if mips > 1 { 0x1000 | 0x400008 } else { 0x1000 });
    for _ in 0..4 {
        word(&mut out, 0);
    }
    word(&mut out, dxgi);
    // A plain 2D surface, one of it, and nothing said about how its alpha is meant.
    word(&mut out, 3);
    word(&mut out, 0);
    word(&mut out, 1);
    word(&mut out, 0);
    out
}

mod levels;
pub use levels::Levels;

#[cfg(test)]
mod tests;
