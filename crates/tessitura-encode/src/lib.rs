// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Textures encoded: a level block-compressed whole, only where it changed or over the one it replaces, and a level below one built straight from
//! its stored blocks by `tessitura::mips`' rules. Handed pixels, returns bytes; `tessitura::write_dds` wraps them
//! in a file.

mod blocks;
mod exact;
mod keep;
mod memo;
mod over;
mod reduce;

pub use blocks::{encode, encode_region, encode_regions, encode_with, Encoded, Memo, Quality, Target};
pub use over::encode_over;
pub use reduce::reduced;

use tessitura::Format;

/// Whether a level of `format` is encoded here: every format read but BC2, BC6H, signed values, small floats, sixteen bits
/// a channel and an index map.
pub fn encodes(format: Format) -> bool {
    !matches!(format, Format::Bc2 | Format::Bc4Snorm | Format::Bc5Snorm | Format::Bc6h | Format::Rgba16f | Format::Rgba16 | Format::Rg16 | Format::Rg16Snorm | Format::Rg11b10f | Format::R32Uint)
}

/// Whether a level of `format` is encoded here for a [`Target`] that is `coarse`: those [`encodes`] holds, and the formats
/// of sixteen unsigned bits a channel, as a signed one's levels would lose what lies below zero.
pub fn encodes_coarsely(format: Format) -> bool {
    encodes(format) || matches!(format, Format::Rgba16 | Format::Rg16)
}

/// Why a level was not encoded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("{0:?} is not a format this encodes")]
    Format(Format),

    #[error("the image is {found} bytes and its size needs {wanted}")]
    Image { wanted: usize, found: usize },

    #[error("the level is {found} bytes and the image needs {wanted}")]
    Level { wanted: usize, found: usize },

    #[error("the region reaches past the image")]
    Region,

    #[error("BC1 would drop the image's alpha")]
    Alpha,
}
