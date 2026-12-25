// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use tessitura::{decode, write_dds, Dds, Format, Image};

use super::*;
use crate::Quality;

fn noise(width: u32, height: u32) -> Image {
    let mut seed = 0x9e37_79b9u32;
    let rgba = (0..width * height * 4)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed >> 24) as u8
        })
        .collect();
    Image { width, height, rgba }
}

fn decoded(level: &[u8], format: Format, width: u32, height: u32) -> Image {
    let file = write_dds(format.dxgi(false), width, height, &[level]).unwrap();
    decode(&Dds::read(&file).unwrap(), 0).unwrap()
}

fn target(format: Format) -> Target {
    Target { format, quality: Quality::Basic, opaque: false, exact: [false; 4], punched: false, coarse: false }
}

fn kept(over: &[u8], shipped: &[u8], size: usize) -> Vec<usize> {
    (0..shipped.len() / size).filter(|&at| over[at * size..(at + 1) * size] == shipped[at * size..(at + 1) * size]).collect()
}

#[test]
fn a_level_encoded_over_its_shipped_one_keeps_each_block_that_decodes_to_its_texels_an_edge_block_by_those_inside_and_encodes_the_rest() {
    let shipped = encode(&noise(10, 6), target(Format::Bc7)).unwrap().level;
    let mut drawn = decoded(&shipped, Format::Bc7, 10, 6);
    drawn.rgba[4..8].copy_from_slice(&[255, 0, 0, 255]);
    drawn.rgba[20..24].copy_from_slice(&[0, 255, 0, 255]);
    let over = encode_over(&drawn, target(Format::Bc7), &shipped).unwrap().level;
    assert_eq!(kept(&over, &shipped, 16), [2, 3, 4, 5]);
}

#[test]
fn a_block_is_kept_by_the_channels_its_format_holds() {
    let shipped = encode(&noise(4, 4), target(Format::Bc5)).unwrap().level;
    let mut drawn = decoded(&shipped, Format::Bc5, 4, 4);
    drawn.rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|texel| texel[2..].copy_from_slice(&[90, 30]));
    assert_eq!(encode_over(&drawn, target(Format::Bc5), &shipped).unwrap().level, shipped);
}

#[test]
fn a_shipped_level_of_another_size_is_refused() {
    let shipped = encode(&noise(8, 4), target(Format::Bc7)).unwrap().level;
    assert_eq!(encode_over(&noise(8, 4), target(Format::Bc7), &shipped[16..]), Err(Refusal::Level { wanted: 32, found: 16 }));
}
