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
fn a_clear_unit_reads_as_colour_and_alpha_zero_in_every_format_with_alpha() {
    for (dxgi, format) in [(71, Format::Bc1), (74, Format::Bc2), (77, Format::Bc3), (98, Format::Bc7)] {
        let unit = clear_unit(dxgi).unwrap();
        assert_eq!(unit.len(), format.unit().1);
        assert!(format.decode_block(unit).iter().all(|t| *t == [0, 0, 0, 0]), "{format:?}");
    }
    assert_eq!(clear_unit(28), Some(&[0u8; 4][..]));
    assert!(clear_unit(80).is_none());
}
