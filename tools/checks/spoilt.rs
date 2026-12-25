// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! No reader panics on a file spoilt at random.

use tessitura::image::png_of;
use tessitura::{write_dds, Format, Image};

// A DDS file's two headers, where most of what a reader believes is claimed.
const HEAD: usize = 148;

fn whole() -> Vec<Vec<u8>> {
    let mut files: Vec<Vec<u8>> = Format::ALL
        .into_iter()
        .map(|format| {
            let levels: Vec<Vec<u8>> = [(16, 8), (8, 4), (4, 2)].into_iter().map(|(w, h)| (0..format.bytes_for(w, h)).map(|i| (i * 37) as u8).collect()).collect();
            write_dds(format.dxgi(false), 16, 8, &levels.iter().map(Vec::as_slice).collect::<Vec<_>>()).unwrap()
        })
        .collect();
    files.push(png_of(&Image { width: 9, height: 7, rgba: (0..9 * 7 * 4).map(|i| (i * 11) as u8).collect() }).unwrap());
    files.push(spoilt::JPEG.to_vec());
    files
}

#[test]
fn no_reader_panics_on_a_file_spoilt_at_random_cut_short_or_claiming_the_largest_numbers() {
    for file in whole() {
        spoiling::each(&file, HEAD, 1_500, |bytes| spoilt::READERS.iter().for_each(|(_, read)| read(bytes)));
    }
}
