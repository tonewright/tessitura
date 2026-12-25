// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Each reader of Tessitura as a function over any bytes. None may panic, hang or take memory its bytes do not earn.

use tessitura::image::{image_of, kind_in, shape_of};
use tessitura::mips::{glance, picture_rules, small};
use tessitura::{decode, Dds, Format, InTurn, ViewMut};

/// A JPEG of eight texels a side, as this holds no encoder of one.
pub const JPEG: &[u8] = include_bytes!("../../../crates/tessitura/src/image/eight.jpg");

/// One reader.
pub type Reader = fn(&[u8]);

/// The readers by name, as the fuzz targets are called.
pub const READERS: [(&str, Reader); 3] = [("dds", dds), ("levels", levels), ("picture", picture)];

/// The bytes as a DDS file: its header, every level's place, its smallest levels decoded, and one folded from its top.
pub fn dds(bytes: &[u8]) {
    let Ok(file) = Dds::read(bytes) else { return };
    let header = file.header;
    for mip in 0..header.mips {
        let _ = header.face_range_of(header.faces.count() - 1, mip);
    }
    let _ = decode(&file, header.mips - 1);
    let _ = small(bytes, 16);
    for side in [16, 4096] {
        let _ = glance(&header, side, |range| bytes.get(range).map(<[u8]>::to_vec));
    }
    if let Ok(top) = file.level(0) {
        let _ = tessitura_encode::reduced(header.format, header.width, header.height, top, &picture_rules(header.is_srgb()), 3, &InTurn);
    }
}

/// The bytes as one stored level: the first four say its format, sides and pitch, and the rest are its blocks.
pub fn levels(bytes: &[u8]) {
    let Some((&[format, width, height, past], stored)) = bytes.split_first_chunk::<4>() else { return };
    let format = Format::ALL[usize::from(format) % Format::ALL.len()];
    let (width, height) = (u32::from(width), u32::from(height));
    let pitch = width as usize * 4 + usize::from(past);
    let mut rgba = vec![0; pitch * height as usize];
    let _ = format.decode_into(stored, ViewMut { width, height, pitch, rgba: &mut rgba }, &InTurn);
}

/// The bytes as a PNG or a JPEG.
pub fn picture(bytes: &[u8]) {
    let Some(kind) = kind_in(bytes) else { return };
    // A fuzzer reaches a decoder's faults with small pictures as well as with ones of gigabytes.
    if shape_of(kind, bytes).is_some_and(|shape| u64::from(shape.width) * u64::from(shape.height) <= 1 << 20) {
        let _ = image_of(kind, bytes);
    }
}
