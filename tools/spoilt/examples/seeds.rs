// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes one small file of every format a reader takes, for the fuzzer to start from: `cargo run -p spoilt --example
//! seeds -- <folder>`.

use tessitura::image::png_of;
use tessitura::{write_dds, Format, Image};

fn main() {
    let to = std::path::PathBuf::from(std::env::args().nth(1).expect("the folder to write"));
    let put = |reader: &str, name: String, bytes: Vec<u8>| {
        std::fs::create_dir_all(to.join(reader)).expect("a folder is made");
        std::fs::write(to.join(reader).join(name), bytes).expect("a seed is written");
    };
    for (at, format) in Format::ALL.into_iter().enumerate() {
        let level: Vec<u8> = (0..format.bytes_for(16, 8)).map(|i| (i * 37) as u8).collect();
        put("dds", format!("{format:?}.dds"), write_dds(format.dxgi(false), 16, 8, &[&level]).expect("a DDS"));
        put("levels", format!("{format:?}"), [&[at as u8, 16, 8, 4][..], &level].concat());
    }
    put("picture", "eight.jpg".into(), spoilt::JPEG.to_vec());
    put("picture", "rgba.png".into(), png_of(&Image { width: 9, height: 7, rgba: vec![90; 9 * 7 * 4] }).expect("a PNG"));
}
