// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pixel formats a texture is read in. Anything outside the list is refused by name rather than guessed at.

use crate::runner::{self, Runner};
use crate::{Refusal, ViewMut};
use dxgi_family::typed;

/// A class of formats whose texels are stored alike, whatever their colour space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Bc1,
    Bc2,
    Bc3,
    /// One channel. A mask, usually.
    Bc4,
    /// Two channels — how a normal map is stored when the third is rebuilt.
    Bc5,
    /// [`Bc4`](Self::Bc4), its values from minus one to one; it decodes clamped to zero and one, as a half float does.
    Bc4Snorm,
    /// [`Bc5`](Self::Bc5), its values from minus one to one; it decodes clamped to zero and one, as a half float does.
    Bc5Snorm,
    /// Three channels of half floats, unsigned; it decodes clamped to zero and one.
    Bc6h,
    Bc7,
    /// Straight bytes, in either channel order.
    Rgba8,
    Bgra8,
    /// Four channels of half floats, uncompressed; it decodes clamped to zero and one, and the GPU samples it as it is.
    Rgba16f,
    /// Four channels of sixteen-bit unsigned integers read as zero to one, uncompressed: a lookup table, often.
    Rgba16,
    /// Two channels of sixteen-bit unsigned integers read as zero to one, uncompressed; the GPU samples
    /// blue as zero and alpha as one.
    Rg16,
    /// Two channels of sixteen-bit signed integers read as minus one to one, uncompressed; it decodes
    /// clamped to zero and one, as a half float does.
    Rg16Snorm,
    /// Two bytes a pixel, red and green, uncompressed, which the GPU samples with blue zero and alpha one. An older header states it as luminance and alpha.
    Rg8,
    /// Three unsigned small floats packed in four bytes, red and green of eleven bits and blue of ten: what a
    /// renderer's lighting is often kept in; it decodes clamped to zero and one as a half float does.
    Rg11b10f,
    /// Four bytes a pixel of one unsigned integer, uncompressed: an index map, which a shader loads texel by
    /// texel and never samples.
    R32Uint,
    /// One byte a pixel, uncompressed. Most files state it by a legacy header's `DDPF_LUMINANCE` and eight bits.
    R8,
}

impl Format {
    /// Every format a texture is read in.
    pub const ALL: [Format; 19] = [
        Self::Bc1,
        Self::Bc2,
        Self::Bc3,
        Self::Bc4,
        Self::Bc5,
        Self::Bc4Snorm,
        Self::Bc5Snorm,
        Self::Bc6h,
        Self::Bc7,
        Self::Rgba8,
        Self::Bgra8,
        Self::Rgba16f,
        Self::Rgba16,
        Self::Rg16,
        Self::Rg16Snorm,
        Self::Rg8,
        Self::Rg11b10f,
        Self::R32Uint,
        Self::R8,
    ];

    /// Whether DXGI `dxgi` says its values are gamma-encoded. Many files are tagged wrongly.
    pub fn is_srgb(dxgi: u32) -> bool {
        dxgi_family::is_srgb(dxgi)
    }

    /// The class DXGI `dxgi` is read as; none for one not read here.
    pub fn from_dxgi(dxgi: u32) -> Option<Self> {
        Some(match dxgi {
            70..=72 => Self::Bc1,
            73..=75 => Self::Bc2,
            76..=78 => Self::Bc3,
            79..=80 => Self::Bc4,
            81 => Self::Bc4Snorm,
            82..=83 => Self::Bc5,
            84 => Self::Bc5Snorm,
            // BC6H_TYPELESS and BC6H_UF16. The signed 96 decodes to other values from the same bits.
            94..=95 => Self::Bc6h,
            97..=99 => Self::Bc7,
            // R8_TYPELESS and R8_UNORM. The integer and signed members are
            // left out: nothing samples a mask through them.
            60..=61 => Self::R8,
            27..=29 => Self::Rgba8,
            87 | 88 | 90..=93 => Self::Bgra8,
            // A typeless member is read as the member of its family files are seen to hold: R16G16B16A16's as its float,
            // and R16G16's as none, as both its float and its UNORM are. The integer members are left out, and the
            // signed ones but R16G16's: nothing samples a picture through them.
            9..=10 => Self::Rgba16f,
            11 => Self::Rgba16,
            35 => Self::Rg16,
            37 => Self::Rg16Snorm,
            48..=49 => Self::Rg8,
            26 => Self::Rg11b10f,
            // R32_UINT alone of its family: an index a shader loads. No file was seen to hold its float and signed
            // members.
            42 => Self::R32Uint,
            _ => return None,
        })
    }

    /// The DXGI number to write for this class, gamma-encoded or not.
    ///
    /// The inverse of [`from_dxgi`] where a class has one spelling each way,
    /// which every format here does. A pre-DX10 file has no number of its own,
    /// so this is what a reader of one reports.
    ///
    /// [`from_dxgi`]: Self::from_dxgi
    pub fn dxgi(self, srgb: bool) -> u32 {
        match (self, srgb) {
            (Self::Bc1, false) => 71,
            (Self::Bc1, true) => 72,
            (Self::Bc2, false) => 74,
            (Self::Bc2, true) => 75,
            (Self::Bc3, false) => 77,
            (Self::Bc3, true) => 78,
            (Self::Bc4, _) => 80,
            (Self::Bc4Snorm, _) => 81,
            (Self::Bc5, _) => 83,
            (Self::Bc5Snorm, _) => 84,
            (Self::Bc6h, _) => 95,
            (Self::Bc7, false) => 98,
            (Self::Bc7, true) => 99,
            (Self::R8, _) => 61,
            (Self::Rgba8, false) => 28,
            (Self::Rgba8, true) => 29,
            (Self::Bgra8, false) => 87,
            (Self::Bgra8, true) => 91,
            (Self::Rgba16f, _) => 10,
            (Self::Rgba16, _) => 11,
            (Self::Rg16, _) => 35,
            (Self::Rg16Snorm, _) => 37,
            (Self::Rg8, _) => 49,
            (Self::Rg11b10f, _) => 26,
            (Self::R32Uint, _) => 42,
        }
    }

    /// The pre-DX10 spelling. `bits` is `dwRGBBitCount` and `red` the red channel's mask, which together separate one
    /// uncompressed layout from another.
    pub fn from_fourcc(fourcc: &[u8], bits: u32, red: u32) -> Option<Self> {
        Some(match fourcc {
            b"DXT1" => Self::Bc1,
            b"DXT2" | b"DXT3" => Self::Bc2,
            b"DXT4" | b"DXT5" => Self::Bc3,
            b"BC4U" | b"ATI1" => Self::Bc4,
            b"BC4S" => Self::Bc4Snorm,
            b"BC5U" | b"ATI2" => Self::Bc5,
            b"BC5S" => Self::Bc5Snorm,
            [0, 0, 0, 0] if bits == 32 && red == 0xff => Self::Rgba8,
            [0, 0, 0, 0] if bits == 32 && red == 0xff_0000 => Self::Bgra8,
            // D3DFMT_G16R16: red the low sixteen bits, as DirectXTex writes R16G16_UNORM by default.
            [0, 0, 0, 0] if bits == 32 && red == 0xffff => Self::Rg16,
            // Eight bits and no fourcc is a single channel, whatever the flags
            // call it -- `DDPF_LUMINANCE` here, and the mask is `0x000000ff`.
            [0, 0, 0, 0] if bits == 8 => Self::R8,
            // D3DFMT_A8L8, as DirectXTex writes R8G8_UNORM by default: its luminance is sampled in red, its alpha in green.
            [0, 0, 0, 0] if bits == 16 && red == 0xff => Self::Rg8,
            // D3DFMT_A16B16G16R16F and D3DFMT_A16B16G16R16, which a pre-DX10 header writes as a number where a fourcc
            // stands.
            [113, 0, 0, 0] => Self::Rgba16f,
            [36, 0, 0, 0] => Self::Rgba16,
            _ => return None,
        })
    }

    /// How tall one row of storage is, and how many bytes it takes.
    ///
    /// Four pixels for a block format, one for an uncompressed surface. What
    /// makes sampling possible: a row is contiguous, and rows are independent.
    pub fn row_of(self, width: u32) -> (u32, usize) {
        match self {
            Self::Rgba8 | Self::Bgra8 | Self::Rgba16f | Self::Rgba16 | Self::Rg16 | Self::Rg16Snorm | Self::Rg8 | Self::Rg11b10f | Self::R8 | Self::R32Uint => {
                (1, self.bytes_for(width, 1))
            }
            _ => (4, self.bytes_for(width, 4)),
        }
    }

    /// The smallest independently addressable unit along a row: how many pixels
    /// wide it is, and how many bytes it occupies.
    ///
    /// One pixel for an uncompressed surface, one 4×4 block for a compressed
    /// one. What makes *column* sampling possible, in the same way [`row_of`]
    /// makes row sampling possible: units are laid out left to right and each
    /// one decodes without its neighbours, so every Nth can be lifted out and
    /// the result is a narrower surface of the same format.
    ///
    /// [`row_of`]: Self::row_of
    pub fn unit(self) -> (u32, usize) {
        match self {
            Self::Rgba8 | Self::Bgra8 | Self::Rgba16f | Self::Rgba16 | Self::Rg16 | Self::Rg16Snorm | Self::Rg8 | Self::Rg11b10f | Self::R8 | Self::R32Uint => {
                (1, self.bytes_for(1, 1))
            }
            _ => (4, self.bytes_for(4, 4)),
        }
    }

    /// Bytes one mip of this size occupies; the largest number there is where no memory could hold it.
    pub fn bytes_for(self, width: u32, height: u32) -> usize {
        let blocks = |n: u32| n.div_ceil(4).max(1) as usize;
        let (across, down, each) = match self {
            Self::Bc1 | Self::Bc4 | Self::Bc4Snorm => (blocks(width), blocks(height), 8),
            Self::Bc2 | Self::Bc3 | Self::Bc5 | Self::Bc5Snorm | Self::Bc6h | Self::Bc7 => (blocks(width), blocks(height), 16),
            Self::Rgba16f | Self::Rgba16 => (width as usize, height as usize, 8),
            Self::Rgba8 | Self::Bgra8 | Self::Rg16 | Self::Rg16Snorm | Self::Rg11b10f | Self::R32Uint => (width as usize, height as usize, 4),
            Self::Rg8 => (width as usize, height as usize, 2),
            Self::R8 => (width as usize, height as usize, 1),
        };
        across.saturating_mul(down).saturating_mul(each)
    }

    /// How many channels of data the format holds, which the decode cannot say afterwards: one channel decodes into red
    /// alone, as the GPU samples it.
    pub fn channels(self) -> u8 {
        match self {
            Self::Bc4 | Self::Bc4Snorm | Self::R8 | Self::R32Uint => 1,
            Self::Bc5 | Self::Bc5Snorm | Self::Rg16 | Self::Rg16Snorm | Self::Rg8 => 2,
            Self::Bc6h | Self::Rg11b10f => 3,
            Self::Bc1 | Self::Bc2 | Self::Bc3 | Self::Bc7 | Self::Rgba8 | Self::Bgra8 | Self::Rgba16f | Self::Rgba16 => 4,
        }
    }

    /// Whether [`Format::decode`] gives a level of DXGI `dxgi` as the GPU samples it, texel for texel: none wider than a
    /// byte a channel, a signed member or one whose fourth channel is unused.
    pub fn decodes_exactly(dxgi: u32) -> bool {
        Self::from_dxgi(dxgi).is_some() && !Self::wide(dxgi) && !Self::signed(dxgi) && !matches!(dxgi, 42 | 88 | 92 | 93)
    }

    /// Whether DXGI `dxgi` holds more than a byte a channel, a float's or sixteen bits, which is light stored linearly;
    /// a byte a channel is taken to hold sRGB, whatever its tag says.
    pub fn wide(dxgi: u32) -> bool {
        matches!(Self::from_dxgi(dxgi), Some(Self::Bc6h | Self::Rgba16f | Self::Rgba16 | Self::Rg16 | Self::Rg16Snorm | Self::Rg11b10f))
    }

    /// Whether DXGI `dxgi` is a signed member of its family, which a shader samples from −1 to 1.
    pub fn signed(dxgi: u32) -> bool {
        matches!(dxgi, 37 | 81 | 84)
    }

    /// One level of this format decoded into texels the caller owns, their size the level's, as [`Format::decode`] gives
    /// them: a large one in bands on `runner`'s threads, one under a megapixel on this thread alone.
    pub fn decode_into(self, bytes: &[u8], texels: ViewMut, runner: &dyn Runner) -> Result<(), Refusal> {
        self.decode_banded(bytes, texels, runner, 0)
    }

    pub(crate) fn decode_banded(self, bytes: &[u8], texels: ViewMut, runner: &dyn Runner, least: u32) -> Result<(), Refusal> {
        let ViewMut { width, height, pitch, rgba } = texels;
        let (wanted, across) = (self.bytes_for(width, height), width as usize * 4);
        if bytes.len() < wanted {
            return Err(Refusal::Truncated { wanted, found: bytes.len() });
        }
        if width == 0 || height == 0 {
            return Ok(());
        }
        let room = (height as usize - 1).checked_mul(pitch.max(across)).and_then(|above| above.checked_add(across)).unwrap_or(usize::MAX);
        if pitch < across || rgba.len() < room {
            return Err(Refusal::Room { wanted: room, found: rgba.len() });
        }
        let (row_height, row_bytes) = self.row_of(width);
        let tall = (BAND / width).max(least).max(1).next_multiple_of(row_height);
        if tall >= height || (width as usize * height as usize) < SHARED_FROM {
            self.decode_band(&bytes[..wanted], width as usize, &mut rgba[..room], pitch);
            return Ok(());
        }
        let bands = rgba[..room].chunks_mut(tall as usize * pitch).zip(bytes[..wanted].chunks((tall / row_height) as usize * row_bytes));
        runner::each(runner, bands, || (), |(), (out, bytes)| self.decode_band(bytes, width as usize, out, pitch));
        Ok(())
    }

    fn decode_band(self, bytes: &[u8], width: usize, out: &mut [u8], pitch: usize) {
        if self.unit().0 == 4 {
            return crate::blocks::band(self, bytes, width, out, pitch);
        }
        let (width, pitch) = if pitch == width * 4 { (out.len() / 4, out.len()) } else { (width, pitch) };
        for (out, bytes) in out.chunks_mut(pitch).zip(bytes.chunks_exact(width * self.unit().1)) {
            let texels = out[..width * 4].as_chunks_mut::<4>().0.iter_mut();
            match self {
                Self::Bgra8 => texels.zip(bytes.as_chunks::<4>().0).for_each(|(texel, p)| *texel = Self::Bgra8.texel(p)),
                Self::Rg8 => texels.zip(bytes.as_chunks::<2>().0).for_each(|(texel, p)| *texel = Self::Rg8.texel(p)),
                Self::R8 => texels.zip(bytes.as_chunks::<1>().0).for_each(|(texel, p)| *texel = Self::R8.texel(p)),
                Self::Rgba16f => texels.zip(bytes.as_chunks::<8>().0).for_each(|(texel, p)| *texel = Self::Rgba16f.texel(p)),
                Self::Rgba16 => texels.zip(bytes.as_chunks::<8>().0).for_each(|(texel, p)| *texel = Self::Rgba16.texel(p)),
                Self::Rg16 => texels.zip(bytes.as_chunks::<4>().0).for_each(|(texel, p)| *texel = Self::Rg16.texel(p)),
                Self::Rg16Snorm => texels.zip(bytes.as_chunks::<4>().0).for_each(|(texel, p)| *texel = Self::Rg16Snorm.texel(p)),
                Self::Rg11b10f => texels.zip(bytes.as_chunks::<4>().0).for_each(|(texel, p)| *texel = Self::Rg11b10f.texel(p)),
                Self::R32Uint => texels.zip(bytes.as_chunks::<4>().0).for_each(|(texel, p)| *texel = Self::R32Uint.texel(p)),
                _ => out[..width * 4].copy_from_slice(bytes),
            }
        }
    }

    /// One pixel of an uncompressed surface, its unit's bytes, as four bytes a reader of its content sees: a single
    /// channel in red as the GPU samples it, a half float or a signed value clamped to zero and one, sixteen bits rounded to
    /// eight; a block format's pixel as nothing.
    #[inline]
    pub fn texel(self, p: &[u8]) -> [u8; 4] {
        let half = |at: usize| HALF_BYTES[usize::from(u16::from_le_bytes([p[at], p[at + 1]]))];
        let wide = |at: usize| ((u32::from(u16::from_le_bytes([p[at], p[at + 1]])) * 255 + 32_767) / 65_535) as u8;
        let signed = |at: usize| ((i32::from(i16::from_le_bytes([p[at], p[at + 1]]).max(0)) * 255 + 16_383) / 32_767) as u8;
        match self {
            // The byte in red, zero in green and blue, one in alpha. Replicating it across the three would be a
            // different texture from the one the shader was compiled against.
            Self::R8 => [p[0], 0, 0, 255],
            Self::Rg8 => [p[0], p[1], 0, 255],
            Self::Bgra8 => [p[2], p[1], p[0], p[3]],
            Self::Rgba16f => [half(0), half(2), half(4), half(6)],
            Self::Rgba16 => [wide(0), wide(2), wide(4), wide(6)],
            Self::Rg16 => [wide(0), wide(2), 0, 255],
            Self::Rg16Snorm => [signed(0), signed(2), 0, 255],
            // An eleven- or ten-bit float is a half float's exponent and the top of its mantissa, with no sign.
            Self::Rg11b10f => {
                let packed = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
                let small = |bits: u32, shift: u32| HALF_BYTES[(bits << shift) as usize];
                [small(packed & 0x7ff, 4), small((packed >> 11) & 0x7ff, 4), small(packed >> 22, 5), 255]
            }
            Self::Rgba8 => [p[0], p[1], p[2], p[3]],
            Self::R32Uint => [u32::from_le_bytes([p[0], p[1], p[2], p[3]]).min(255) as u8, 0, 0, 255],
            Self::Bc1 | Self::Bc2 | Self::Bc3 | Self::Bc4 | Self::Bc5 | Self::Bc4Snorm | Self::Bc5Snorm | Self::Bc6h | Self::Bc7 => [0; 4],
        }
    }
}

// A quarter of a megabyte of texels, which stay in a core's own cache while a band is worked.
const BAND: u32 = 1 << 16;

// Waking another thread costs more than a smaller level does to decode.
const SHARED_FROM: usize = 1 << 20;

static HALF_BYTES: std::sync::LazyLock<Box<[u8]>> = std::sync::LazyLock::new(|| (0..=u16::MAX).map(|bits| crate::blocks::unit_byte(dxgi_family::half(bits))).collect());

#[cfg(test)]
mod tests;

/// The DXGI format a shader samples a texture stored as `dxgi` in: the format itself, signed, sRGB or with an unused
/// alpha as it is, and the member a view reads it as where the file says only typeless ([`typed`]). None where this
/// crate cannot read the texture.
pub fn sampled(dxgi: u32) -> Option<u32> {
    Format::from_dxgi(dxgi)?;
    Some(typed(dxgi))
}
