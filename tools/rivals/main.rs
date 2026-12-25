// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tessitura's decoders beside two others', on one thread and one picture:
//! `cargo run --release --manifest-path tools/rivals/Cargo.toml`.

use tessitura::{Format, InTurn, ViewMut};

#[path = "../../crates/tessitura-encode/examples/speed/picture.rs"]
mod picture;
use picture::{median, picture, stored, SIDE};

fn blocks(level: &[u8], size: usize, rgba: &mut [u8], one: impl Fn(&[u8], &mut [u8])) {
    let row = SIDE as usize / 4;
    for (at, block) in level.chunks_exact(size).enumerate() {
        one(block, &mut rgba[(at / row * SIDE as usize * 4 + at % row * 4) * 4..]);
    }
}
fn main() {
    let picture = picture();
    let texels = (SIDE * SIDE) as usize;
    let size = dds::Size::new(SIDE, SIDE);
    let pitch = SIDE as usize * 4;
    use dds::Format as D;
    println!("million texels a second, one thread\n\nformat       tessitura      dds bcdec_rs   texels that differ from dds");
    for (ours, theirs) in [
        (Format::Bc1, D::BC1_UNORM), (Format::Bc2, D::BC2_UNORM), (Format::Bc3, D::BC3_UNORM), (Format::Bc4, D::BC4_UNORM), (Format::Bc5, D::BC5_UNORM),
        (Format::Bc4Snorm, D::BC4_SNORM), (Format::Bc5Snorm, D::BC5_SNORM), (Format::Bc6h, D::BC6H_UF16), (Format::Bc7, D::BC7_UNORM),
        (Format::Rgba8, D::R8G8B8A8_UNORM), (Format::Bgra8, D::B8G8R8A8_UNORM), (Format::Rgba16f, D::R16G16B16A16_FLOAT), (Format::Rgba16, D::R16G16B16A16_UNORM),
        (Format::Rg16, D::R16G16_UNORM), (Format::Rg16Snorm, D::R16G16_SNORM), (Format::Rg8, D::R8G8_UNORM), (Format::Rg11b10f, D::R11G11B10_FLOAT), (Format::R8, D::R8_UNORM),
    ] {
        let level = stored(ours, &picture);
        let (mut a, mut b, mut c) = (vec![0u8; texels * 4], vec![0u8; texels * 4], vec![0u8; texels * 4]);
        let t = median(|| ours.decode_into(&level, ViewMut::of(SIDE, SIDE, &mut a), &InTurn).unwrap());
        let d = median(|| dds::decode(&mut &level[..], dds::ImageViewMut::new(&mut b, size, dds::ColorFormat::RGBA_U8).unwrap(), theirs, &Default::default()).unwrap());
        let mut run = |size: usize, f: fn(&[u8], &mut [u8], usize)| Some(median(|| blocks(&level, size, &mut c, |block, out| f(block, out, pitch))));
        let p = match ours {
            Format::Bc1 => run(8, bcdec_rs::bc1),
            Format::Bc2 => run(16, bcdec_rs::bc2),
            Format::Bc3 => run(16, bcdec_rs::bc3),
            Format::Bc7 => run(16, bcdec_rs::bc7),
            _ => None,
        };
        let speed = |t: f64| (texels as f64 / 1e6 / t).round();
        let (mut differ, mut most) = (0, 0);
        for (x, y) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
            if x != y { differ += 1; most = most.max(x.iter().zip(y).map(|(x, y)| x.abs_diff(*y)).max().unwrap()); }
        }
        let first = a.chunks_exact(4).zip(b.chunks_exact(4)).find(|(x, y)| x != y);
        println!("{:<12} {:>8} {:>8} {:>8}   {differ} by {most}, first {first:?}", format!("{ours:?}"), speed(t), speed(d), p.map_or("-".into(), |p| speed(p).to_string()));
    }
}
