// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use intel_tex_2::{bc7, RgbaSurface};

use super::*;

fn shipped() -> (Vec<[u8; 4]>, Vec<u8>) {
    let texels: Vec<[u8; 4]> = (0..64 * 64u32)
        .map(|i| {
            let (x, y, noise) = (i % 64, i / 64, i.wrapping_mul(2_654_435_761) >> 24);
            let alpha = match (x / 16 + y / 16) % 4 {
                0 => [102u8, 103, 105, 129][(noise % 4) as usize],
                1 => (x * 4 + y) as u8,
                2 => (noise / 2 + 64) as u8,
                _ => 255,
            };
            [(x * 4) as u8, (y * 4) as u8, ((x ^ y) * 3) as u8, alpha]
        })
        .collect();
    let rgba: Vec<u8> = texels.concat();
    let mut blocks = vec![0u8; 16 * 16 * 16];
    bc7::compress_blocks_into(&bc7::alpha_basic_settings(), &RgbaSurface { data: &rgba, width: 64, height: 64, stride: 256 }, &mut blocks);
    (texels, blocks)
}

fn block_texels(blocks: &[u8], at: usize) -> Texels {
    Format::Bc7.decode_block(&blocks[at * 16..at * 16 + 16])
}

#[test]
fn a_block_of_modes_4_to_7_reads_and_writes_back_bit_for_bit() {
    let (_, blocks) = shipped();
    let mut seen = [false; 4];
    for block in blocks.as_chunks::<16>().0 {
        if let Some(single) = read(block) {
            seen[single.mode as usize - 4] = true;
            assert_eq!(&write(&single)[..], block, "mode {}", single.mode);
        }
    }
    assert_eq!(seen, [true; 4]);
}

#[test]
fn a_block_whose_colour_changed_keeps_the_shipped_blocks_alpha_bit_for_bit_and_refits_its_colour() {
    let (_, blocks) = shipped();
    let alpha = [false, false, false, true];
    let mut repaired = 0;
    for at in 0..blocks.len() / 16 {
        let floor = &blocks[at * 16..at * 16 + 16];
        let mut texels = block_texels(&blocks, at);
        for texel in &mut texels {
            (texel[0], texel[1], texel[2]) = (texel[1] / 2 + 60, texel[2], texel[0] / 3 + 20);
        }
        if read(floor).is_none() {
            continue;
        }
        let block = from_floor(floor, &texels, alpha).unwrap();
        let back = Format::Bc7.decode_block(&block);
        assert!(back.iter().zip(&texels).all(|(b, t)| b[3] == t[3]));
        let worst = back.iter().zip(&texels).flat_map(|(b, t)| (0..3).map(move |c| b[c].abs_diff(t[c]))).max().unwrap();
        assert!(worst <= 24, "block {at}: off by {worst}");
        repaired += 1;
    }
    assert!(repaired > blocks.len() / 16 / 2, "{repaired}");
    let mut moved = block_texels(&blocks, 0);
    moved[3][3] = moved[3][3].wrapping_add(1);
    assert_eq!(from_floor(&blocks[..16], &moved, alpha), None);
}
