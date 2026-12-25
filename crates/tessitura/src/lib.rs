// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A texture's bytes read into texels, and texels into a texture's bytes: DDS files, the PNG and JPEG a texture is made
//! from, the formats a GPU samples, and the levels below an image.
//!
//! It is handed bytes somebody else read, and nothing here opens a file. Work goes to the threads its caller lends
//! ([`Runner`]) or, where a new image is returned, to the rayon pool it is called in, or to its caller's thread without the
//! `rayon` feature. What a texture is for, and which
//! picture it is, are its caller's.
//!
//! A file's top level, decoded:
//!
//! ```
//! use tessitura::{decode, Dds, Refusal};
//!
//! fn top(file: &[u8]) -> Result<tessitura::Image, Refusal> {
//!     decode(&Dds::read(file)?, 0)
//! }
//! # let red = tessitura::write_dds(28, 1, 1, &[&[255, 0, 0, 255]])?;
//! # assert_eq!(top(&red)?.rgba, [255, 0, 0, 255]);
//! # Ok::<(), Refusal>(())
//! ```
//!
//! Many files, one buffer kept between them, which is the larger half of the speed, as a new one's memory costs more to
//! map than to fill:
//!
//! ```
//! use tessitura::{Dds, InTurn, Refusal, ViewMut};
//!
//! fn each(files: &[Vec<u8>], mut seen: impl FnMut(u32, u32, &[u8])) -> Result<(), Refusal> {
//!     let mut texels = Vec::new();
//!     for file in files {
//!         let dds = Dds::read(file)?;
//!         let level = dds.level(0)?; // refused where the file is shorter than it says, before room is made
//!         let (width, height) = (dds.width(), dds.height());
//!         texels.resize(width as usize * height as usize * 4, 0);
//!         dds.format().decode_into(level, ViewMut::of(width, height, &mut texels), &InTurn)?;
//!         seen(width, height, &texels);
//!     }
//!     Ok(())
//! }
//! # let green = tessitura::write_dds(49, 1, 1, &[&[0, 9]])?;
//! # each(&[green], |width, height, texels| assert_eq!((width, height, texels), (1, 1, &[0, 9, 0, 255][..])))?;
//! # Ok::<(), Refusal>(())
//! ```

#[cfg(target_arch = "x86_64")]
mod avx2;
mod bc7;
mod blocks;
mod dds;
mod floats;
mod format;
pub mod image;
pub mod light;
mod punch;
pub mod mips;
pub mod normals;
pub mod runner;
pub mod sample;

#[cfg(test)]
mod crop_tests;
#[cfg(test)]
mod tests;

#[doc(hidden)]
pub use bc7::shapes as bc7_shapes;
pub use blocks::{clear_unit, Texels};
pub use dds::{full_chain, smallest_at_least, write as write_dds, Dds, Faces, Header, Levels, Sample, HEAD};
pub use dxgi_family::{element_bytes, typed, typeless};
pub use dxgi_family::{in_space, ColourSpace};
pub use format::{sampled, Format};
pub use punch::{bc1_one_colour, bc1_punched};
#[cfg(feature = "rayon")]
pub use runner::Pool;
pub use runner::{InTurn, Runner};

/// Which decoding this build makes: moved whenever a file decodes to other texels, so a cache of what
/// was decoded, keyed on it, decodes again.
pub const READING: u32 = 3;

/// A decoded surface, eight bits a channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Texels in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// `width * height * 4`, RGBA.
    pub rgba: Vec<u8>,
}

impl Image {
    /// Its texels, row by row.
    pub fn pixels(&self) -> impl Iterator<Item = [u8; 4]> + '_ {
        self.rgba.as_chunks::<4>().0.iter().map(|p| [p[0], p[1], p[2], p[3]])
    }

    /// The image borrowed.
    pub fn view(&self) -> View<'_> {
        View { width: self.width, height: self.height, rgba: &self.rgba }
    }

    /// The texels inside `rect`, as much of it as lies on the image.
    pub fn cropped(&self, rect: Rect) -> Image {
        let Rect { width, height, .. } = self.within(rect);
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        self.rows_into(rect, &mut rgba);
        Image { width, height, rgba }
    }

    /// The rows of the texels inside `rect`, as much of it as lies on the image, added to the end of `out`.
    pub fn rows_into(&self, rect: Rect, out: &mut Vec<u8>) {
        for row in self.rows_of(self.within(rect)) {
            out.extend_from_slice(&self.rgba[row]);
        }
    }

    /// The texels inside `rect`, as much of it as lies on the image, made those of `from`, an image of its size.
    pub fn copy_rect(&mut self, from: &Image, rect: Rect) {
        for row in self.rows_of(self.within(rect)) {
            self.rgba[row.clone()].copy_from_slice(&from.rgba[row]);
        }
    }

    fn within(&self, rect: Rect) -> Rect {
        let (x, y) = (rect.x.min(self.width), rect.y.min(self.height));
        Rect { x, y, width: rect.width.min(self.width - x), height: rect.height.min(self.height - y) }
    }

    fn rows_of(&self, rect: Rect) -> impl Iterator<Item = std::ops::Range<usize>> + use<> {
        let (stride, x, width) = (self.width as usize * 4, rect.x as usize * 4, rect.width as usize * 4);
        (rect.y as usize..(rect.y + rect.height) as usize).map(move |y| y * stride + x..y * stride + x + width)
    }
}

/// An image's texels borrowed: RGBA, row by row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View<'a> {
    /// Texels in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub rgba: &'a [u8],
}

/// Texels a caller owns and a decode writes: RGBA, each row `pitch` bytes after the one above.
#[derive(Debug)]
pub struct ViewMut<'a> {
    /// Texels in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// Bytes from the start of a row to the start of the next, at least `width * 4`; what lies between is left alone.
    pub pitch: usize,
    /// The bytes written, of which the last row needs `width * 4` alone.
    pub rgba: &'a mut [u8],
}

impl<'a> ViewMut<'a> {
    /// Texels whose rows follow one another with nothing between.
    pub fn of(width: u32, height: u32, rgba: &'a mut [u8]) -> Self {
        Self { width, height, pitch: width as usize * 4, rgba }
    }
}

/// A rectangle of texels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// Its first column.
    pub x: u32,
    /// Its first row.
    pub y: u32,
    /// Its columns.
    pub width: u32,
    /// Its rows.
    pub height: u32,
}

/// A format a DDS header states: a DX10 header's DXGI number, or an older header's FourCC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stated {
    /// A `DXGI_FORMAT`.
    Dxgi(u32),
    /// Four letters, or an older format's number.
    FourCc([u8; 4]),
}

impl std::fmt::Display for Stated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Stated::Dxgi(dxgi) => f.write_str(&dxgi_family::format_name(*dxgi)),
            Stated::FourCc(code) if code.iter().all(u8::is_ascii_graphic) => write!(f, "FourCC {}", String::from_utf8_lossy(code)),
            Stated::FourCc(code) => write!(f, "FourCC {}", u32::from_le_bytes(*code)),
        }
    }
}

/// A reason there is no image here.
///
/// Files come from interrupted downloads and hand conversions, so every one of these is met.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Refusal {
    /// The bytes do not start as a DDS file does, or end inside its header.
    #[error("not a DDS file")]
    NotDds,

    /// The file states a format not read here.
    #[error("{0} is not a texture format this reads")]
    Format(Stated),

    /// A side is zero.
    #[error("the surface has no size")]
    Empty,

    /// A side no texture has.
    #[error("the surface is {0} texels on a side, past any texture")]
    Side(u32),

    /// A level past the last was asked for.
    #[error("mip {mip} of a texture with {mips}")]
    NoSuchMip {
        /// The level asked for.
        mip: u32,
        /// How many there are.
        mips: u32,
    },

    /// A cube's face or an array's layer past the last was asked for.
    #[error("surface {surface} of a texture with {surfaces}")]
    NoSuchSurface {
        /// The surface asked for.
        surface: u32,
        /// How many there are.
        surfaces: u32,
    },

    /// There are fewer bytes than the size and the format take.
    #[error("the file is {found} bytes and its header describes {wanted}")]
    Truncated {
        /// How many bytes it takes.
        wanted: usize,
        /// How many there are.
        found: usize,
    },

    /// The caller's `fetch` gave no bytes for a range it was asked for.
    #[error("bytes {} to {} of the file were not given", .0.start, .0.end)]
    Unfetched(std::ops::Range<usize>),

    /// The buffer to decode into is too small, or its pitch less than a row.
    #[error("the texels take {wanted} bytes and the buffer given holds {found}")]
    Room {
        /// How many bytes the texels take.
        wanted: usize,
        /// How many the buffer holds.
        found: usize,
    },
}

/// Decode one mip of a texture to RGBA.
///
/// Prefer a small mip: a 4096² surface is 16 megapixels of work, and every
/// question this crate answers is settled far below that.
/// [`Dds::smallest_at_least`] picks one.
pub fn decode(dds: &Dds<'_>, mip: u32) -> Result<Image, Refusal> {
    decode_level(&dds.header, mip, dds.level(mip)?)
}

/// Decode a sample the caller has fetched, its ranges laid end to end.
///
/// The pieces are whole rows of storage, so stacking them is a surface in its
/// own right and no seam has to be reasoned about.
pub fn decode_sample(header: &Header, sample: &Sample, bytes: &[u8]) -> Result<Image, Refusal> {
    // Narrowing before decoding rather than resizing after: the decode is the
    // expensive half, and columns thrown away afterwards were decoded for
    // nothing. A no-op unless the sample asked to be narrow.
    let narrowed = sample.narrow(header.format, bytes);
    decode_surface(header.format, sample.width, sample.height, &narrowed)
}

/// Decode one mip whose bytes the caller has fetched by itself.
///
/// The seam that lets an adapter seek: the header says where the mip is, and
/// this turns that slice into pixels without ever seeing the rest of the file.
pub fn decode_level(header: &Header, mip: u32, bytes: &[u8]) -> Result<Image, Refusal> {
    let (width, height) = header.size_of(mip);
    decode_surface(header.format, width, height, bytes)
}

impl Format {
    /// One level of this format, `width` by `height`, decoded as the GPU samples it, each channel as stored: exactly
    /// where [`Format::decodes_exactly`] says so, else a float or a signed value clamped to 0 to 1 and an unused channel
    /// as stored.
    pub fn decode(self, bytes: &[u8], width: u32, height: u32) -> Result<Image, Refusal> {
        decode_surface(self, width, height, bytes)
    }
}

fn decode_surface(format: Format, width: u32, height: u32, bytes: &[u8]) -> Result<Image, Refusal> {
    let wanted = format.bytes_for(width, height);
    if bytes.len() < wanted {
        return Err(Refusal::Truncated { wanted, found: bytes.len() });
    }
    let mut rgba = vec![0u8; width as usize * height as usize * 4];
    // A new buffer's pages are mapped as they are first written, which threads working side by side in small bands wait
    // on each other for: as few bands as still share the work evenly.
    let (runner, threads) = runner::lent();
    let least = height.div_ceil(2 * threads as u32);
    format.decode_banded(bytes, ViewMut::of(width, height, &mut rgba), runner, least)?;
    Ok(Image { width, height, rgba })
}
