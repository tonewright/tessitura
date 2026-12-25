// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use tessitura::image::png_of;
use tessitura::{write_dds, Format, Image};

struct Turns(u64);

impl Turns {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % most
    }
}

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
    let mut turns = Turns(7);
    for file in whole() {
        for turn in 0..1_500 {
            let mut bytes = file.clone();
            for _ in 0..1 + turns.below(6) {
                // Most faults lie in what a header claims.
                let at = turns.below(if turn % 2 == 0 { bytes.len().min(148) } else { bytes.len() });
                bytes[at] = [0, 1, 0x7f, 0x80, 0xff, turns.below(256) as u8][turns.below(6)];
            }
            if turn % 5 == 0 {
                bytes.truncate(turns.below(file.len()));
            }
            spoilt::READERS.iter().for_each(|(_, read)| read(&bytes));
        }
        for word in (8..file.len().min(148) - 4).step_by(4) {
            let mut bytes = file.clone();
            bytes[word..word + 4].fill(0xff);
            spoilt::READERS.iter().for_each(|(_, read)| read(&bytes));
        }
    }
}
