// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The PNG and JPEG files a texture is made from, decoded to its top level: one channel where the file holds one, else
//! RGBA. Nothing here resamples or corrects a colour.

/// The image formats read here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kind {
    /// A JPEG.
    Jpeg,
    /// A PNG.
    Png,
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Kind::Jpeg => "JPEG",
            Kind::Png => "PNG",
        })
    }
}

/// Why there is no picture.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Refusal {
    /// The bytes are not one of the kind, or are broken where its decoder says.
    #[error("the {kind} is not read: {why}")]
    Unread {
        /// What the bytes were read as.
        kind: Kind,
        /// Its decoder's own words.
        why: String,
    },

    /// A side is past [`LARGEST_SIDE`].
    #[error("the picture is {0} texels on a side, past any texture")]
    Side(u32),

    /// There is no memory for so many bytes.
    #[error("there is no memory for the picture's {0} bytes")]
    Memory(usize),

    /// The image to write is not `width * height * 4` bytes, or has no size.
    #[error("the picture is not written: {0}")]
    Unwritten(String),
}

fn unread(kind: Kind, why: impl std::fmt::Display) -> Refusal {
    Refusal::Unread { kind, why: why.to_string() }
}

/// What an image's bytes describe: its size, whether it holds one channel and whether it states sRGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    /// Texels in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// The file holds one channel and no alpha.
    pub grey: bool,
    /// The file says its bytes are gamma-encoded, as WIC reads it: a PNG's `sRGB` chunk, else its `gAMA` of 1/2.2.
    pub srgb: bool,
}

impl Shape {
    /// Bytes in one row of [`pixels_of`].
    pub fn row_pitch(self) -> u32 {
        if self.grey {
            self.width
        } else {
            self.width * 4
        }
    }
}

/// The format `bytes` are in, read from their first ones: a file's name often says another.
pub fn kind_in(bytes: &[u8]) -> Option<Kind> {
    match () {
        () if bytes.starts_with(b"\x89PNG") => Some(Kind::Png),
        () if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) => Some(Kind::Jpeg),
        () => None,
    }
}

/// The longest side of a texture D3D12 creates.
pub const LARGEST_SIDE: u32 = 16384;

/// The shape of the image `bytes`, read from its headers alone; a side past [`LARGEST_SIDE`] is refused.
pub fn shape_of(kind: Kind, bytes: &[u8]) -> Result<Shape, Refusal> {
    let shape = match kind {
        Kind::Jpeg => {
            let mut decoder = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(bytes));
            decoder.decode_headers().map_err(|why| unread(kind, why))?;
            let info = decoder.info().ok_or_else(|| unread(kind, "it states no size"))?;
            Shape { width: u32::from(info.width), height: u32::from(info.height), grey: info.components == 1, srgb: false }
        }
        Kind::Png => {
            let reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().map_err(|why| unread(kind, why))?;
            let info = reader.info();
            Shape { width: info.width, height: info.height, grey: info.color_type == png::ColorType::Grayscale && info.trns.is_none(), srgb: states_srgb(info) }
        }
    };
    let side = shape.width.max(shape.height);
    if side > LARGEST_SIDE { Err(Refusal::Side(side)) } else { Ok(shape) }
}

// DirectXTK's WIC loader takes an `sRGB` chunk as sRGB, else a `gAMA` of exactly 45455, PNG's
// spelling of 1/2.2, and any other gamma as linear; it loads sixteen bits a channel into a format with no
// sRGB member, so such a file is linear whatever it states.
fn states_srgb(info: &png::Info) -> bool {
    info.bit_depth != png::BitDepth::Sixteen && (info.srgb.is_some() || info.gama_chunk.is_some_and(|gamma| gamma.into_scaled() == 45455))
}

/// The image `bytes` decoded to one channel or to RGBA, as its shape says, a few bytes able to describe one of
/// [`LARGEST_SIDE`] a side: a caller with less room asks [`shape_of`] first. Rows of [`Shape::row_pitch`] bytes.
pub fn pixels_of(kind: Kind, bytes: &[u8]) -> Result<Vec<u8>, Refusal> {
    let shape = shape_of(kind, bytes)?;
    let want = shape.row_pitch() as usize * shape.height as usize;
    let mut out = match kind {
        Kind::Jpeg => jpeg_pixels(bytes, shape)?,
        Kind::Png => png_pixels(bytes, shape)?,
    };
    out.resize(want, 0);
    Ok(out)
}

/// The image `bytes` decoded as RGBA texels, a grey one spread over red, green and blue.
pub fn image_of(kind: Kind, bytes: &[u8]) -> Result<crate::Image, Refusal> {
    let shape = shape_of(kind, bytes)?;
    let pixels = pixels_of(kind, bytes)?;
    let rgba = match shape.grey {
        true => {
            let mut rgba = zeroed(pixels.len() * 4)?;
            rgba.as_chunks_mut::<4>().0.iter_mut().zip(&pixels).for_each(|(to, &v)| *to = [v, v, v, 255]);
            rgba
        }
        false => pixels,
    };
    Ok(crate::Image { width: shape.width, height: shape.height, rgba })
}

/// `image` as an 8-bit RGBA PNG, compressed fast.
pub fn png_of(image: &crate::Image) -> Result<Vec<u8>, Refusal> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder.write_header().and_then(|mut file| file.write_image_data(&image.rgba)).map_err(|why| Refusal::Unwritten(why.to_string()))?;
    Ok(out)
}

fn jpeg_pixels(bytes: &[u8], shape: Shape) -> Result<Vec<u8>, Refusal> {
    use zune_core::colorspace::ColorSpace;
    let wanted = if shape.grey { ColorSpace::Luma } else { ColorSpace::RGBA };
    let options = zune_core::options::DecoderOptions::default().jpeg_set_out_colorspace(wanted);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(std::io::Cursor::new(bytes), options);
    let broken = |why| unread(Kind::Jpeg, why);
    decoder.decode_headers().map_err(broken)?;
    let mut out = zeroed(decoder.output_buffer_size().ok_or_else(|| unread(Kind::Jpeg, "it states no size"))?)?;
    decoder.decode_into(&mut out).map_err(broken)?;
    Ok(out)
}

// `vec!` aborts the process where memory is short, and the process may be a game: an image too large for memory is none. A reservation filled by `resize` would write every page the decode then writes again, a tenth of a JPEG's
// decode.
#[allow(unsafe_code)]
fn zeroed(len: usize) -> Result<Vec<u8>, Refusal> {
    if len == 0 {
        return Ok(Vec::new());
    }
    let layout = std::alloc::Layout::array::<u8>(len).map_err(|_| Refusal::Memory(len))?;
    // SAFETY: `layout` is not zero-sized, and a vector of `len` zeroed bytes takes the allocation with the layout it would
    // have made itself.
    unsafe {
        let at = std::alloc::alloc_zeroed(layout);
        if at.is_null() { Err(Refusal::Memory(len)) } else { Ok(Vec::from_raw_parts(at, len, len)) }
    }
}

fn png_pixels(bytes: &[u8], shape: Shape) -> Result<Vec<u8>, Refusal> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::EXPAND);
    let broken = |why| unread(Kind::Png, why);
    let mut reader = decoder.read_info().map_err(broken)?;
    let mut raw = zeroed(reader.output_buffer_size().ok_or(Refusal::Memory(usize::MAX))?)?;
    let frame = reader.next_frame(&mut raw).map_err(broken)?;
    raw.truncate(frame.buffer_size());
    if shape.grey || frame.color_type == png::ColorType::Rgba {
        return Ok(raw);
    }
    let mut out = zeroed(shape.width as usize * shape.height as usize * 4)?;
    let texels = out.as_chunks_mut::<4>().0.iter_mut();
    match frame.color_type {
        png::ColorType::Rgb => texels.zip(raw.as_chunks::<3>().0).for_each(|(to, p)| *to = [p[0], p[1], p[2], 0xff]),
        png::ColorType::GrayscaleAlpha => texels.zip(raw.as_chunks::<2>().0).for_each(|(to, p)| *to = [p[0], p[0], p[0], p[1]]),
        png::ColorType::Grayscale => texels.zip(&raw).for_each(|(to, &p)| *to = [p, p, p, 0xff]),
        png::ColorType::Rgba | png::ColorType::Indexed => return Err(unread(Kind::Png, "its colours are not expanded")),
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
