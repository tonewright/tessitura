// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compresses textures to BC1, BC3, BC4, BC5 and BC7, and writes plain 8-bit formats: a whole level, several at once, or
//! only the blocks that changed.
//!
//! You pass an image and get the bytes of a level. `tessitura::write_dds` puts levels in a file, and
//! `tessitura::mips::chain` makes the smaller ones.
//!
//! ```
//! use tessitura::{write_dds, Format, Image};
//! use tessitura_encode::{encode, Quality, Target};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let image = Image { width: 8, height: 8, rgba: [90, 140, 30, 255].repeat(64) };
//! let encoded = encode(&image, Target::for_image(Format::Bc7, Quality::Basic, &image))?;
//! let file = write_dds(Format::Bc7.dxgi(true), image.width, image.height, &[&encoded.level])?;
//! # assert_eq!(file.len(), 148 + 64);
//! # Ok(())
//! # }
//! ```

mod blocks;
mod exact;
mod keep;
mod memo;
mod once;
mod over;

pub use blocks::{encode, encode_levels, encode_region, encode_regions, Encoded, Quality, Target};
pub use memo::Memo;
pub use over::encode_over;

use tessitura::Format;

/// Whether a level of `format` is encoded here: every format read but BC2, BC6H, signed values, small floats, sixteen bits
/// a channel and an index map.
pub fn encodes(format: Format) -> bool {
    matches!(format, Format::Bc1 | Format::Bc3 | Format::Bc4 | Format::Bc5 | Format::Bc7 | Format::Rgba8 | Format::Bgra8 | Format::Rg8 | Format::R8)
}

/// Whether a level of `format` is encoded here for a [`Target`] that is `coarse`: those [`encodes`] holds, and the formats
/// of sixteen unsigned bits a channel, as a signed one's levels would lose what lies below zero.
pub fn encodes_coarsely(format: Format) -> bool {
    encodes(format) || matches!(format, Format::Rgba16 | Format::Rg16)
}

/// Why a level was not encoded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Refusal {
    /// The format is read but not written here.
    #[error("{0:?} is not a format this encodes")]
    Format(Format),

    /// The image's bytes are not its width by its height, or it has no size.
    #[error("the image is {found} bytes and its size needs {wanted}")]
    Image {
        /// How many bytes its size takes.
        wanted: usize,
        /// How many there are.
        found: usize,
    },

    /// The level's bytes are not the image's size in the format.
    #[error("the level is {found} bytes and the image needs {wanted}")]
    Level {
        /// How many bytes the image takes in the format.
        wanted: usize,
        /// How many there are.
        found: usize,
    },

    /// A rectangle lies past the image's edge.
    #[error("the region reaches past the image")]
    Region,

    /// BC1 holds no alpha but, where the target is punched, 0 and 255.
    #[error("BC1 would drop the image's alpha")]
    Alpha,
}

#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct Readme;
