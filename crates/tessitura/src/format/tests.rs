// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::InTurn;

#[test]
fn every_dxgi_variant_of_a_block_format_is_the_same_format() {
    // Typeless, UNORM and UNORM_SRGB decode identically; only the colour space
    // claim differs, and that is `is_srgb`'s business.
    assert_eq!(Format::from_dxgi(70), Some(Format::Bc1));
    assert_eq!(Format::from_dxgi(72), Some(Format::Bc1));
    assert_eq!(Format::from_dxgi(77), Some(Format::Bc3));
    assert_eq!(Format::from_dxgi(83), Some(Format::Bc5));
    assert_eq!(Format::from_dxgi(95), Some(Format::Bc6h));
    assert_eq!(Format::from_dxgi(98), Some(Format::Bc7));
    assert_eq!(Format::from_dxgi(99), Some(Format::Bc7));
}

#[test]
fn a_format_this_does_not_read_is_none_rather_than_a_guess() {
    assert_eq!(Format::from_dxgi(96), None);
    assert_eq!(Format::from_dxgi(0), None);
    assert_eq!(Format::from_dxgi(9999), None);
}

#[test]
fn the_pre_dx10_spellings_are_read() {
    assert_eq!(Format::from_fourcc(b"DXT1", 0, 0), Some(Format::Bc1));
    assert_eq!(Format::from_fourcc(b"DXT5", 0, 0), Some(Format::Bc3));
    assert_eq!(Format::from_fourcc(b"ATI2", 0, 0), Some(Format::Bc5));
    assert_eq!(Format::from_fourcc(b"BC5U", 0, 0), Some(Format::Bc5));
    assert_eq!(Format::from_fourcc(b"XXXX", 0, 0), None);
    assert_eq!(Format::from_fourcc(&[36, 0, 0, 0], 0, 0), Some(Format::Rgba16));
}

#[test]
fn an_uncompressed_pre_dx10_surface_of_four_bytes_is_told_by_where_its_red_lies() {
    let four = |red: u32| Format::from_fourcc(&[0, 0, 0, 0], 32, red);
    assert_eq!([0xff, 0xff_0000, 0xffff, 0x3ff0_0000].map(four), [Some(Format::Rgba8), Some(Format::Bgra8), Some(Format::Rg16), None]);
}

#[test]
fn an_uncompressed_surface_of_eight_bits_is_one_channel_of_sixteen_with_red_in_the_low_byte_two_and_of_other_widths_none() {
    assert_eq!(Format::from_fourcc(&[0, 0, 0, 0], 8, 0xff), Some(Format::R8));
    assert_eq!(Format::from_fourcc(&[0, 0, 0, 0], 24, 0xff), None);
    assert_eq!([0xff, 0xffff, 0xf800].map(|red| Format::from_fourcc(&[0, 0, 0, 0], 16, red)), [Some(Format::Rg8), None, None]);
    assert_eq!(Format::from_fourcc(&[0, 0, 0, 0], 0, 0xff), None);
}

#[test]
fn two_bytes_a_pixel_are_red_and_green_as_stored_and_their_signed_and_integer_kin_are_not_read() {
    assert_eq!([48, 49, 50, 51, 52].map(crate::sampled), [Some(49), Some(49), None, None, None]);
    assert_eq!((Format::Rg8.bytes_for(3, 2), Format::Rg8.unit(), Format::Rg8.row_of(3), Format::Rg8.channels()), (12, (1, 2), (1, 6), 2));
    let mut out = [0u8; 8];
    Format::Rg8.decode_into(&[0x00, 0x40, 0xff, 0x81], ViewMut::of(2, 1, &mut out), &InTurn).unwrap();
    assert_eq!(out, [0, 0x40, 0, 255, 0xff, 0x81, 0, 255]);
}

#[test]
fn one_byte_a_pixel_measures_and_samples_as_one_channel() {
    assert_eq!(Format::from_dxgi(61), Some(Format::R8));
    assert_eq!(Format::R8.bytes_for(2048, 2048), 2048 * 2048);
    assert_eq!(Format::Rgba8.bytes_for(32768, 32768), 32768 * 32768 * 4);
    assert_eq!(Format::R8.row_of(2048), (1, 2048));
    assert_eq!(Format::Rgba16f.row_of(2048), (1, 16_384));
    assert_eq!(Format::R8.unit(), (1, 1));
    assert_eq!(Format::Rgba16f.unit(), (1, 8));
    let mut out = [0u8; 8];
    Format::R8.decode_into(&[0x00, 0x40], ViewMut::of(2, 1, &mut out), &InTurn).unwrap();
    assert_eq!(out, [0, 0, 0, 255, 0x40, 0, 0, 255]);
}

#[test]
fn a_mip_occupies_whole_blocks() {
    // 4096² BC7 is one byte a pixel.
    assert_eq!(Format::Bc7.bytes_for(4096, 4096), 16_777_216);
    assert_eq!(Format::Bc1.bytes_for(4096, 4096), 8_388_608);
    assert_eq!(Format::Bgra8.bytes_for(64, 64), 16_384);
    assert_eq!(Format::Rgba16f.bytes_for(64, 64), 32_768);
}

/// The tail of a mip chain is smaller than one block and still occupies one.
/// Getting this wrong walks the chain off the end of the file.
#[test]
fn a_mip_below_one_block_still_costs_a_block() {
    for size in [1, 2, 3, 4] {
        assert_eq!(Format::Bc7.bytes_for(size, size), 16, "{size}");
        assert_eq!(Format::Bc1.bytes_for(size, size), 8, "{size}");
    }
    // Not square, and not a multiple of four either way: two blocks across,
    // one down.
    assert_eq!(Format::Bc7.bytes_for(5, 3), 2 * 16);
}

#[test]
fn a_single_channel_format_says_so_before_its_pixels_are_asked() {
    assert_eq!(Format::R8.channels(), 1);
    assert_eq!(Format::Bc4.channels(), 1);
    assert_eq!(Format::Bc5.channels(), 2);
    assert_eq!(Format::Bc7.channels(), 4);
    assert_eq!(Format::Bc1.channels(), 4);
}

#[test]
fn a_bc6h_block_decodes_where_it_lies_its_values_clamped_to_zero_and_one() {
    let block = |r: u128, g: u128, b: u128| (0b00011 | r << 5 | g << 15 | b << 25 | r << 35 | g << 45 | b << 55).to_le_bytes();
    let bytes: Vec<u8> = [block(1023, 0, 1023), block(0, 1023, 0)].concat();
    let mut out = vec![0; 8 * 4 * 4];
    Format::Bc6h.decode_into(&bytes, ViewMut::of(8, 4, &mut out), &InTurn).unwrap();
    assert_eq!((&out[..4], &out[16..20], &out[(3 * 8 + 7) * 4..]), (&[255, 0, 255, 255][..], &[0, 255, 0, 255][..], &[0, 255, 0, 255][..]));
}

#[test]
fn a_texture_is_sampled_in_the_format_it_states_and_a_typeless_one_in_its_family_s_unorm() {
    assert_eq!([84, 81, 88, 93, 99, 61].map(super::sampled), [84, 81, 88, 93, 99, 61].map(Some));
    assert_eq!([82, 97, 60, 90, 92].map(super::sampled), [83, 98, 61, 87, 88].map(Some));
    assert_eq!(super::sampled(2), None);
}

#[test]
fn a_half_float_texture_is_sampled_as_itself_and_decodes_clamped_to_zero_and_one() {
    assert_eq!((Format::from_dxgi(10), Format::from_fourcc(&[113, 0, 0, 0], 0, 0)), (Some(Format::Rgba16f), Some(Format::Rgba16f)));
    assert_eq!((crate::sampled(9), crate::sampled(10)), (Some(10), Some(10)));
    let bytes: Vec<u8> = [0x3800u16, 0x3c00, 0x4000, 0xbc00, 0, 0x7e00, 0x3400, 0x3c00].iter().flat_map(|h| h.to_le_bytes()).collect();
    let mut out = vec![0; 2 * 4];
    Format::Rgba16f.decode_into(&bytes, ViewMut::of(2, 1, &mut out), &InTurn).unwrap();
    assert_eq!(out, [128, 255, 255, 0, 0, 0, 64, 255]);
}

#[test]
fn a_packed_small_float_texture_reads_as_three_channels_of_four_bytes_a_pixel_clamped_to_zero_and_one() {
    assert_eq!((Format::from_dxgi(26), crate::sampled(26)), (Some(Format::Rg11b10f), Some(26)));
    assert_eq!((Format::Rg11b10f.bytes_for(3, 2), Format::Rg11b10f.unit(), Format::Rg11b10f.channels()), (24, (1, 4), 3));
    let packed = |r: u32, g: u32, b: u32| (r | g << 11 | b << 22).to_le_bytes();
    let bytes: Vec<u8> = [packed(0x380, 0x3c0, 0x1a0), packed(0x400, 0, 0x1e0)].concat();
    let mut out = vec![0; 2 * 4];
    Format::Rg11b10f.decode_into(&bytes, ViewMut::of(2, 1, &mut out), &InTurn).unwrap();
    assert_eq!(out, [128, 255, 64, 255, 255, 0, 255, 255]);
}

#[test]
fn an_index_map_is_read_as_one_unsigned_integer_a_pixel() {
    assert_eq!([42, 41, 43].map(crate::sampled), [Some(42), None, None]);
    assert_eq!((Format::R32Uint.bytes_for(3, 2), Format::R32Uint.unit(), Format::R32Uint.channels()), (24, (1, 4), 1));
    assert!(!Format::decodes_exactly(42) && !Format::wide(42));
    let bytes: Vec<u8> = [7u32, 300].iter().flat_map(|n| n.to_le_bytes()).collect();
    let mut out = vec![0; 2 * 4];
    Format::R32Uint.decode_into(&bytes, ViewMut::of(2, 1, &mut out), &InTurn).unwrap();
    assert_eq!(out, [7, 0, 0, 255, 255, 0, 0, 255]);
}

#[test]
fn a_sixteen_bit_texture_is_sampled_as_itself_rounded_to_a_byte_a_signed_one_clamped_and_its_float_and_integer_kin_are_not_read() {
    assert_eq!([11, 35].map(Format::from_dxgi), [Some(Format::Rgba16), Some(Format::Rg16)]);
    assert_eq!([11, 35, 37].map(crate::sampled), [Some(11), Some(35), Some(37)]);
    assert_eq!([33, 34, 36, 38].map(crate::sampled), [None; 4]);
    assert!(Format::ALL.iter().all(|format| Format::from_dxgi(format.dxgi(false)) == Some(*format)));
    assert_eq!((Format::Rgba16.bytes_for(3, 2), Format::Rgba16.unit(), Format::Rgba16.channels()), (48, (1, 8), 4));
    assert_eq!((Format::Rg16.bytes_for(3, 2), Format::Rg16.row_of(3), Format::Rg16.channels()), (24, (1, 12), 2));
    assert_eq!((Format::Rg16Snorm.bytes_for(3, 2), Format::Rg16Snorm.unit(), Format::Rg16Snorm.channels()), (24, (1, 4), 2));
    assert!(Format::signed(37) && Format::wide(37) && !Format::signed(35));
    let words = |w: &[u16]| w.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    let mut out = vec![0; 2 * 4];
    Format::Rg16.decode_into(&words(&[0xffff, 0x8080, 0x7f, 0x81]), ViewMut::of(2, 1, &mut out), &InTurn).unwrap();
    assert_eq!(out, [255, 128, 0, 255, 0, 1, 0, 255]);
    Format::Rg16Snorm.decode_into(&words(&[0x7fff, 0x4000, 0xffff, 0x8000]), ViewMut::of(2, 1, &mut out), &InTurn).unwrap();
    assert_eq!(out, [255, 128, 0, 255, 0, 0, 0, 255]);
    Format::Rgba16.decode_into(&words(&[0xffff, 0, 0x8080, 0x7f, 0x81, 0xff00, 1, 0xfeff]), ViewMut::of(2, 1, &mut out), &InTurn).unwrap();
    assert_eq!(out, [255, 0, 128, 0, 1, 254, 0, 254]);
}

#[test]
fn a_level_decodes_exactly_only_where_it_is_unsigned_integer_with_every_channel_used() {
    assert_eq!([98, 99, 71, 83, 28, 49].map(Format::decodes_exactly), [true; 6]);
    assert_eq!([81, 84, 88, 93, 95, 10, 11, 35, 37, 26, 2].map(Format::decodes_exactly), [false; 11]);
}

#[test]
fn a_level_no_memory_could_hold_is_refused_whatever_its_format() {
    for format in Format::ALL {
        assert!(matches!(format.decode(&[0; 64], u32::MAX, u32::MAX), Err(crate::Refusal::Truncated { found: 64, .. })), "{format:?}");
    }
    assert_eq!(Format::Rgba16f.bytes_for(u32::MAX, u32::MAX), usize::MAX);
}
