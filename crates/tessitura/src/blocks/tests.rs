// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::tests::noise;
use crate::{clear_unit, Format, InTurn, ViewMut};

const BC1_THIRD: [u8; 8] = [0x00, 0x08, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff];
const BC4_SEVENTH: [u8; 8] = [1, 0, 0x92, 0x24, 0x49, 0x92, 0x24, 0x49];

#[test]
fn a_block_interpolates_rounded_as_the_gpu_does() {
    assert_eq!(Format::Bc1.decode_block(&BC1_THIRD)[0][0], 3);
    assert_eq!(Format::Bc4.decode_block(&BC4_SEVENTH)[0][0], 1);
    assert_eq!(Format::Bc3.decode_block(&[BC4_SEVENTH, BC1_THIRD].concat())[0][3], 1);
    let sevenths = [3, 0, 0x92, 0x24, 0x49, 0x92, 0x24, 0x49]; // 6 * 3 / 7, nearer 3 than 2
    assert_eq!(Format::Bc3.decode_block(&[sevenths, BC1_THIRD].concat())[0][3], 3);
    let pair = Format::Bc5.decode_block(&[BC4_SEVENTH, BC4_SEVENTH].concat())[0];
    assert_eq!((pair[0], pair[1]), (1, 1));
}

#[test]
fn a_block_reads_the_channels_it_lacks_as_the_gpu_samples_them() {
    assert_eq!(Format::Bc4.decode_block(&[200, 200, 0, 0, 0, 0, 0, 0]), [[200, 0, 0, 255]; 16]);
    assert_eq!(Format::Bc5.decode_block(&[200, 200, 0, 0, 0, 0, 0, 0, 90, 90, 0, 0, 0, 0, 0, 0]), [[200, 90, 0, 255]; 16]);
    assert_eq!(Format::Bc1.decode_block(&[0, 0, 0x00, 0x08, 0xff, 0xff, 0xff, 0xff]), [[0; 4]; 16]);
}

#[test]
fn a_signed_block_decodes_clamped_to_zero_and_one_by_its_signed_ends() {
    let half = [0x40, 0xc0, 0, 0, 0, 0, 0, 0];
    assert_eq!(Format::Bc4Snorm.decode_block(&half), [[129, 0, 0, 255]; 16]);
    let between = [0x7f, 0x80, 0x92, 0x24, 0x49, 0x92, 0x24, 0x49];
    assert_eq!(Format::Bc5Snorm.decode_block(&[between, half].concat()), [[182, 129, 0, 255]; 16]);
    assert_eq!(Format::Bc4Snorm.decode_block(&[0xc0, 0x40, 0, 0, 0, 0, 0, 0]), [[0, 0, 0, 255]; 16]);
}

#[test]
fn a_surface_is_its_blocks_texels_up_to_a_partial_last_block() {
    let (width, height) = (61usize, 38usize);
    for format in [Format::Bc1, Format::Bc2, Format::Bc3, Format::Bc4, Format::Bc5, Format::Bc4Snorm, Format::Bc5Snorm, Format::Bc6h, Format::Bc7] {
        let bytes = noise(format.bytes_for(width as u32, height as u32));
        let mut out = vec![0u8; width * height * 4];
        format.decode_into(&bytes, ViewMut::of(width as u32, height as u32, &mut out), &InTurn).unwrap();
        for (at, block) in bytes.chunks_exact(format.unit().1).enumerate() {
            for (i, texel) in format.decode_block(block).iter().enumerate() {
                let (x, y) = (at % 16 * 4 + i % 4, at / 16 * 4 + i / 4);
                if x < width && y < height {
                    assert_eq!(&out[(y * width + x) * 4..][..4], texel, "{format:?} at {x}, {y}");
                }
            }
        }
    }
}

#[test]
fn a_run_of_blocks_side_by_side_is_each_blocks_own_texels_and_nothing_past_them() {
    for (format, codes) in [
        (Format::Bc1, vec![]),
        (Format::Bc2, vec![]),
        (Format::Bc3, vec![]),
        (Format::Bc4, vec![]),
        (Format::Bc5, vec![]),
        (Format::Bc4Snorm, vec![]),
        (Format::Bc5Snorm, vec![]),
        (Format::Bc6h, (0..32).collect::<Vec<u8>>()),
    ] {
        let size = format.unit().1;
        for across in [1, 7, 8, 61] {
            let mut blocks = noise(size * across * 1024);
            for (at, block) in blocks.chunks_exact_mut(size).enumerate().filter(|_| !codes.is_empty()) {
                block[0] = block[0] & !31 | codes[at % codes.len()];
            }
            for (at, block) in blocks.chunks_exact_mut(size).enumerate().filter(|(at, _)| at % 5 == 0) {
                block[..size / 2].fill(if at % 2 == 0 { 0 } else { 0xff });
            }
            for blocks in blocks.chunks_exact(size * across) {
                let pitch = across * 16 + 12;
                let [mut fast, mut plain] = [(); 2].map(|()| vec![0xAA; pitch * 4]);
                super::row(format, blocks, &mut fast, pitch);
                super::plain(format, blocks, &mut plain, pitch);
                assert!(fast == plain, "{format:?}, {across} across");
            }
        }
    }
}

#[test]
fn every_pair_of_ends_is_mixed_as_the_plain_decoder_mixes_them() {
    let indices = (0..16u64).fold(0, |bits, at| bits | (at % 8) << (3 * at));
    let colours: Vec<u8> = (0..=u16::MAX).flat_map(|first| [first.to_le_bytes(), first.wrapping_mul(40_503).to_le_bytes(), [0xe4, 0x1b], [0xe4, 0x1b]].concat()).collect();
    let reds: Vec<u8> = (0..=u16::MAX).flat_map(|ends| (u64::from(ends) | indices << 16).to_le_bytes()).collect();
    let alphas: Vec<u8> = reds.as_chunks::<8>().0.iter().flat_map(|red| [*red, [0; 8]].concat()).collect();
    for (format, blocks) in [(Format::Bc1, colours), (Format::Bc4, reds.clone()), (Format::Bc4Snorm, reds), (Format::Bc3, alphas)] {
        for blocks in blocks.chunks(format.unit().1 * 256) {
            let [mut fast, mut plain] = [(); 2].map(|()| vec![0; 256 * 64]);
            super::row(format, blocks, &mut fast, 256 * 16);
            super::plain(format, blocks, &mut plain, 256 * 16);
            assert!(fast == plain, "{format:?}");
        }
    }
}

#[test]
fn a_clear_unit_reads_as_colour_and_alpha_zero_in_every_format_with_alpha() {
    for (dxgi, format) in [(71, Format::Bc1), (74, Format::Bc2), (77, Format::Bc3), (98, Format::Bc7)] {
        let unit = clear_unit(dxgi).unwrap();
        assert_eq!(unit.len(), format.unit().1);
        assert!(format.decode_block(unit).iter().all(|t| *t == [0, 0, 0, 0]), "{format:?}");
    }
    assert_eq!(clear_unit(28), Some(&[0u8; 4][..]));
    assert!(clear_unit(80).is_none());
}
