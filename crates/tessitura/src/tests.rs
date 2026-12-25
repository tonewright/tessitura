// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{runner, Dds, Format, InTurn, Refusal, Runner, ViewMut};

#[test]
fn a_dds_that_is_not_one_refuses_before_anything_is_decoded() {
    assert_eq!(Dds::read(b"nope").unwrap_err(), Refusal::NotDds);
}

pub(crate) fn noise(len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    while out.len() < len {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        out.extend_from_slice(&seed.to_le_bytes());
    }
    out.truncate(len);
    out
}

#[test]
fn a_surface_decoded_in_bands_is_its_rows_of_blocks_whoever_runs_them_and_leaves_what_lies_past_a_row() {
    for format in [Format::Bc1, Format::Bc3, Format::Bc5, Format::Bc7, Format::Bgra8, Format::Rgba8] {
        for (width, height) in [(2048u32, 1024u32), (1022, 1030)] {
            let bytes = noise(format.bytes_for(width, height));
            let (across, (tall, row)) = (width as usize * 4, format.row_of(width));
            let rows = bytes.chunks(row).enumerate().flat_map(|(at, bytes)| {
                let tall = tall.min(height - at as u32 * tall);
                let mut texels = vec![0; across * tall as usize];
                format.decode_into(bytes, ViewMut::of(width, tall, &mut texels), &InTurn).unwrap();
                texels
            });
            let rows: Vec<u8> = rows.collect();
            for runner in [&InTurn as &dyn Runner, runner::lent().0] {
                let pitch = across + 12;
                let mut rgba = vec![7; pitch * height as usize];
                format.decode_into(&bytes, ViewMut { width, height, pitch, rgba: &mut rgba }, runner).unwrap();
                assert!(rgba.chunks(pitch).zip(rows.chunks(across)).all(|(got, row)| got[..across] == *row && got[across..] == [7; 12]), "{format:?} {width}x{height}");
            }
        }
    }
}

#[test]
fn texels_too_few_for_a_level_are_refused_before_one_is_written() {
    let mut rgba = [7; 8 * 8 * 4];
    let bytes = noise(Format::Bc7.bytes_for(8, 8));
    let too_few = [
        ViewMut { width: 8, height: 5, pitch: 1 << 62, rgba: &mut [7; 1024] },
        ViewMut { width: 8, height: 8, pitch: 33, rgba: &mut rgba[..] },
        ViewMut { width: 8, height: 8, pitch: 31, rgba: &mut [7; 1024] },
    ]
    .map(|texels| Format::Bc7.decode_into(&bytes, texels, &InTurn));
    assert!(matches!(too_few, [Err(Refusal::Room { .. }), Err(Refusal::Room { wanted: 263, found: 256 }), Err(Refusal::Room { .. })]), "{too_few:?}");
    assert_eq!(rgba, [7; 256]);
}

#[test]
fn a_surface_of_one_row_of_blocks_takes_any_pitch() {
    let mut rgba = [7; 8];
    Format::Bc1.decode_into(&[0; 8], ViewMut { width: 2, height: 1, pitch: 1 << 62, rgba: &mut rgba }, &InTurn).unwrap();
    assert_eq!(rgba, [0, 0, 0, 255, 0, 0, 0, 255]);
}
