// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use tessitura::{decode, write_dds, Dds, Format, Image};

use super::*;

fn flat(width: u32, height: u32, texel: [u8; 4]) -> Image {
    Image { width, height, rgba: texel.repeat((width * height) as usize) }
}

fn decoded(level: &[u8], format: Format, width: u32, height: u32) -> Image {
    let file = write_dds(format.dxgi(false), width, height, &[level]).unwrap();
    decode(&Dds::read(&file).unwrap(), 0).unwrap()
}

fn target(format: Format) -> Target {
    Target { format, quality: Quality::Basic, opaque: false, exact: [false; 4], punched: false, coarse: false }
}

fn near(a: u8, b: u8, within: u8) -> bool {
    a.abs_diff(b) <= within
}

#[test]
fn a_flat_colour_comes_back_from_every_block_format() {
    let image = flat(8, 8, [200, 100, 50, 180]);
    for (format, channels, within) in
        [(Format::Bc7, 4, 2), (Format::Bc3, 4, 8), (Format::Bc1, 3, 8), (Format::Bc4, 1, 1), (Format::Bc5, 2, 1)]
    {
        let source = if format == Format::Bc1 { flat(8, 8, [200, 100, 50, 255]) } else { image.clone() };
        let back = decoded(&encode(&source, target(format)).unwrap().level, format, 8, 8);
        for p in back.pixels() {
            for (c, (got, want)) in p.iter().zip(&image.rgba).take(channels).enumerate() {
                assert!(near(*got, *want, within), "{format:?} channel {c}: {got} for {want}");
            }
        }
    }
}

#[test]
fn a_side_that_is_not_whole_blocks_is_padded_with_its_edge() {
    let mut image = flat(6, 5, [20, 20, 20, 255]);
    for y in 0..5 {
        let at = ((y * 6 + 5) * 4) as usize;
        image.rgba[at..at + 4].copy_from_slice(&[240, 240, 240, 255]);
    }
    let back = decoded(&encode(&image, target(Format::Bc7)).unwrap().level, Format::Bc7, 6, 5);
    assert_eq!((back.width, back.height), (6, 5));
    for (got, want) in back.pixels().zip(image.pixels()) {
        assert!(near(got[0], want[0], 3), "{got:?} for {want:?}");
    }
}

#[test]
fn regions_rewrite_only_the_blocks_they_touch() {
    let mut image = flat(16, 16, [90, 120, 150, 255]);
    let before = encode(&image, target(Format::Bc7)).unwrap().level;
    for (x, y) in [(5, 5), (6, 5), (5, 6), (6, 6), (13, 13), (14, 13)] {
        let at = (y * 16 + x) * 4;
        image.rgba[at..at + 4].copy_from_slice(&[250, 10, 10, 255]);
    }
    let mut after = before.clone();
    let rects = [Rect { x: 5, y: 5, width: 2, height: 2 }, Rect { x: 13, y: 13, width: 2, height: 1 }, Rect { x: 6, y: 6, width: 1, height: 1 }];
    encode_regions(&image, target(Format::Bc7), &rects, &mut after).unwrap();
    for (block, (old, new)) in before.as_chunks::<16>().0.iter().zip(after.as_chunks::<16>().0).enumerate() {
        assert_eq!(old == new, block != 5 && block != 15, "block {block}");
    }
    let back = decoded(&after, Format::Bc7, 16, 16);
    assert!(near(back.rgba[(5 * 16 + 5) * 4], 250, 3));
}

#[test]
fn uncompressed_formats_take_the_texels_exactly() {
    let image = Image { width: 2, height: 1, rgba: vec![1, 2, 3, 4, 5, 6, 7, 8] };
    assert_eq!(encode(&image, target(Format::Rgba8)).unwrap().level, image.rgba);
    assert_eq!(encode(&image, target(Format::Bgra8)).unwrap().level, vec![3, 2, 1, 4, 7, 6, 5, 8]);
    assert_eq!([Format::R8, Format::Rg8].map(|format| encode(&image, target(format)).unwrap().level), [vec![1, 5], vec![1, 2, 5, 6]]);
    let image = Image { width: 4, height: 2, rgba: (0..32).collect() };
    let mut level = vec![0; 8];
    let rects = [Rect { x: 1, y: 0, width: 2, height: 2 }, Rect { x: 2, y: 1, width: 2, height: 1 }];
    encode_regions(&image, target(Format::R8), &rects, &mut level).unwrap();
    assert_eq!(level, vec![0, 4, 8, 0, 0, 20, 24, 28]);
}

#[test]
fn a_coarse_target_takes_sixteen_unsigned_bits_a_channel_at_a_byte_a_channel() {
    let image = Image { width: 1, height: 1, rgba: vec![0, 1, 128, 255] };
    let level = |format| encode(&image, Target { coarse: true, ..target(format) }).map(|encoded| encoded.level);
    assert_eq!([Format::Rgba16, Format::Rg16].map(level), [Ok(vec![0, 0, 1, 1, 128, 128, 255, 255]), Ok(vec![0, 0, 1, 1])]);
    assert_eq!(level(Format::Rg16Snorm), Err(Refusal::Format(Format::Rg16Snorm)));
}

#[test]
fn what_cannot_be_encoded_is_refused() {
    let image = flat(8, 8, [0, 0, 0, 255]);
    assert_eq!(encode(&image, target(Format::Bc2)), Err(Refusal::Format(Format::Bc2)));
    assert_eq!([Format::Rgba16, Format::Rg16].map(|format| encode(&image, target(format))), [Format::Rgba16, Format::Rg16].map(|format| Err(Refusal::Format(format))));
    let mut level = vec![0; 64];
    let past = Rect { x: 6, y: 0, width: 4, height: 4 };
    assert_eq!(encode_region(&image, target(Format::Bc7), past, &mut level), Err(Refusal::Region));
    let mut short = vec![0; 16];
    let whole = Rect { x: 0, y: 0, width: 8, height: 8 };
    assert_eq!(
        encode_region(&image, target(Format::Bc7), whole, &mut short),
        Err(Refusal::Level { wanted: 64, found: 16 })
    );
    let torn = Image { width: 8, height: 8, rgba: vec![0; 12] };
    assert_eq!(encode(&torn, target(Format::Bc7)), Err(Refusal::Image { wanted: 256, found: 12 }));
}

#[test]
fn a_target_for_an_image_is_opaque_only_where_every_texel_is() {
    let opaque = Target::for_image(Format::Bc7, Quality::Basic, &flat(4, 4, [9, 9, 9, 255]));
    let shows = Target::for_image(Format::Bc7, Quality::Basic, &flat(4, 4, [9, 9, 9, 254]));
    assert_eq!((opaque.opaque, shows.opaque, opaque.punched), (true, false, false));
}

#[test]
fn bc1_writes_an_alpha_of_on_or_off_as_clear_texels_only_where_asked_and_only_in_blocks_holding_one() {
    let colour = |i: u32| if i % 8 >= 4 || i / 8 >= 4 { [(i * 4) as u8, (90 + i % 8 * 9) as u8, 200] } else if i.is_multiple_of(2) { [200, 40, 60] } else { [30, 150, 220] };
    let clear = |i: u32| i % 8 < 4 && i / 8 < 4 && i.is_multiple_of(3);
    let opaque = Image { width: 8, height: 8, rgba: (0u32..64).flat_map(|i| { let [r, g, b] = colour(i); [r, g, b, 255] }).collect() };
    let image = Image { width: 8, height: 8, rgba: (0u32..64).flat_map(|i| { let [r, g, b] = colour(i); [r, g, b, if clear(i) { 0 } else { 255 }] }).collect() };
    let level = encode(&image, Target { punched: true, ..target(Format::Bc1) }).unwrap().level;
    let back = decoded(&level, Format::Bc1, 8, 8);
    let first: Vec<&[u8; 4]> = image.rgba.as_chunks::<4>().0.iter().enumerate().filter(|(i, t)| i % 8 < 4 && i / 8 < 4 && t[3] == 255).map(|(_, t)| t).collect();
    let mean: [u8; 3] = std::array::from_fn(|c| (first.iter().map(|t| t[c] as usize).sum::<usize>() / first.len()) as u8);
    for (i, (made, shipped)) in back.rgba.as_chunks::<4>().0.iter().zip(image.rgba.as_chunks::<4>().0).enumerate() {
        assert_eq!(made[3], shipped[3]);
        assert!(i % 8 >= 4 || i / 8 >= 4 || shipped[3] == 0 || (0..3).all(|c| near(made[c], mean[c], 8)), "{made:?} for {mean:?}");
    }
    assert_eq!(level[8..], encode(&opaque, target(Format::Bc1)).unwrap().level[8..]);
    assert_eq!(encode(&image, target(Format::Bc1)), Err(Refusal::Alpha));
}

#[test]
fn bc1_refuses_an_alpha_it_cannot_hold_in_the_whole_blocks_a_region_touches() {
    let opaque = flat(12, 12, [10, 20, 30, 255]);
    let level = encode(&opaque, target(Format::Bc1)).unwrap().level;
    let touched = Rect { x: 6, y: 6, width: 1, height: 1 };
    for ((x, y), refused) in [((2, 2), false), ((4, 2), false), ((2, 4), false), ((4, 4), true), ((7, 7), true)] {
        let mut image = opaque.clone();
        image.rgba[(y * 12 + x) * 4 + 3] = 100;
        assert_eq!(encode_region(&image, target(Format::Bc1), touched, &mut level.clone()).is_err(), refused, "({x}, {y})");
        assert_eq!(encode(&image, Target { punched: true, ..target(Format::Bc1) }), Err(Refusal::Alpha));
    }
}

#[test]
fn a_channel_held_exact_comes_back_exactly_where_colour_varies() {
    for (format, held, alpha) in [(Format::Bc7, [false, false, true, true], 0), (Format::Bc7, [false, false, false, true], 129), (Format::Bc3, [false, false, false, true], 129)] {
        let mut image = flat(8, 8, [180, 140, 129, alpha]);
        for (at, texel) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            texel[0] = (at * 3) as u8;
            texel[1] = 255 - (at * 2) as u8;
        }
        let encoded = encode(&image, Target { exact: held, ..target(format) }).unwrap();
        assert_eq!(encoded.inexact, 0, "{format:?}");
        let back = decoded(&encoded.level, format, 8, 8);
        for (got, want) in back.pixels().zip(image.pixels()) {
            assert!((0..4).all(|c| !held[c] || got[c] == want[c]), "{format:?} {got:?} for {want:?}");
        }
    }
}

#[test]
fn a_level_encoded_with_a_memo_holding_its_blocks_is_the_level_encoded_alone() {
    let tiled = |shift: usize| {
        let mut image = flat(36, 20, [0, 0, 0, 255]);
        for (at, texel) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (at % 36 + shift, at / 36);
            texel[..3].copy_from_slice(&[(x % 8 * 30) as u8, (y % 8 * 30) as u8, ((x / 8 + y / 8) % 3 * 90) as u8]);
        }
        image
    };
    let held = Target { exact: [true, false, false, false], ..target(Format::Bc7) };
    let mut memo = Memo::default();
    let draft = Target { quality: Quality::Draft, ..target(Format::Bc7) };
    for target in [target(Format::Bc7), draft, held, target(Format::Bc1), target(Format::Bc4)] {
        for shift in [0, 4, 0, 8] {
            assert_eq!(encode_levels(&[(&tiled(shift), target)], Some(&mut memo)), encode(&tiled(shift), target).map(|alone| vec![alone]), "{target:?} {shift}");
        }
    }
}

// Six blocks by two, two of them met again: beside themselves, and in the row below.
fn quilt() -> Image {
    let mut image = flat(24, 8, [0, 0, 0, 255]);
    for (at, texel) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (at % 24, at / 24);
        let x = if y < 4 { x - usize::from(x / 4 == 2) * 4 } else { x % 20 };
        let y = if x / 4 == 0 { y % 4 } else { y };
        texel.copy_from_slice(&[(x * 11 + y * 3) as u8, (y * 29 + x % 5 * 7) as u8, ((x / 4) * 40 + y * 9) as u8, if x / 4 == 3 { (y * 31) as u8 } else { 255 }]);
    }
    image
}

#[test]
fn every_block_of_a_level_is_encoded_as_it_is_alone_one_met_again_with_it() {
    let shown = quilt();
    let mut solid = quilt();
    solid.rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|texel| texel[3] = 255);
    let held = Target { exact: [true, false, false, true], ..target(Format::Bc7) };
    for (image, target) in [
        (&shown, target(Format::Bc7)),
        (&shown, held),
        (&solid, Target { opaque: true, ..target(Format::Bc7) }),
        (&solid, target(Format::Bc1)),
        (&shown, Target { exact: [false, false, false, true], ..target(Format::Bc3) }),
        (&shown, target(Format::Bc4)),
        (&shown, target(Format::Bc5)),
    ] {
        let Encoded { level, inexact } = encode(image, target).unwrap();
        let size = level.len() / 12;
        let mut drifting = 0;
        for (k, block) in level.chunks_exact(size).enumerate() {
            let (x, y) = (k % 6 * 4, k / 6 * 4);
            let rgba = (y..y + 4).flat_map(|row| image.rgba[(row * 24 + x) * 4..(row * 24 + x + 4) * 4].to_vec()).collect();
            let alone = encode(&Image { width: 4, height: 4, rgba }, target).unwrap();
            assert_eq!(block, alone.level, "{target:?} block {k}");
            drifting += alone.inexact;
        }
        assert_eq!(inexact, drifting, "{target:?}");
    }
}

#[test]
fn levels_encoded_together_are_each_as_encoded_alone_and_one_refused_refuses_all() {
    let (large, small) = (quilt(), flat(6, 3, [11, 0, 40, 255]));
    let opaque = Target { opaque: true, ..target(Format::Bc7) };
    let held = |format| Target { exact: [true, false, false, true], ..target(format) };
    let levels = [
        (&large, target(Format::Bc7)), (&small, opaque), (&large, held(Format::Bc7)), (&small, target(Format::Bc1)), (&large, target(Format::Rg8)),
        (&small, held(Format::Bc7)), (&large, held(Format::Bc3)), (&large, opaque),
    ];
    let alone: Vec<Encoded> = levels.iter().map(|(image, target)| encode(image, *target).unwrap()).collect();
    let drifting: Vec<bool> = alone.iter().map(|level| level.inexact > 0).collect();
    assert_eq!(drifting, [false, false, true, false, false, false, true, false]);
    assert_eq!(encode_levels(&levels, None).unwrap(), alone);
    assert_eq!(encode_levels(&levels, Some(&mut Memo::default())).unwrap(), alone);
    assert_eq!(encode_levels(&[], None), Ok(vec![]));
    assert_eq!(encode_levels(&[(&small, opaque), (&large, target(Format::Bc1))], None), Err(Refusal::Alpha));
}

#[test]
fn a_block_met_again_over_other_bytes_is_mended_from_its_own() {
    let noise = Image { width: 4, height: 4, rgba: (0..64u32).map(|at| (at.wrapping_mul(2_654_435_761) >> 21) as u8).collect() };
    let floor = encode(&noise, target(Format::Bc7)).unwrap().level;
    let mut drawn = decoded(&floor, Format::Bc7, 4, 4);
    drawn.rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|texel| texel[0] ^= 9);
    let image = Image { width: 8, height: 4, rgba: drawn.rgba.as_chunks::<16>().0.iter().flat_map(|line| line.repeat(2)).collect() };
    let exact = Target { exact: [false, false, false, true], ..target(Format::Bc7) };
    for (level, mended) in [([floor.clone(), vec![0; 16]], 0), ([vec![0; 16], floor.clone()], 1)] {
        let mut level = level.concat();
        assert_eq!(encode_region(&image, exact, Rect { x: 0, y: 0, width: 8, height: 4 }, &mut level), Ok(1));
        let alphas = |block: usize| Format::Bc7.decode_block(&level[block * 16..][..16]).map(|texel| texel[3]);
        let wanted: [u8; 16] = std::array::from_fn(|at| drawn.rgba[at * 4 + 3]);
        assert_eq!([0, 1].map(|block| alphas(block) == wanted), [mended == 0, mended == 1]);
    }
}

#[test]
fn two_blocks_of_one_hash_are_each_encoded_as_themselves() {
    // The hash multiplies its first eight bytes, less this seed of its own, by the next eight: here by nothing.
    let block = |at: u8| -> [u8; 64] { std::array::from_fn(|i| match i { 0..8 => 0x243f_6a88_85a3_08d3u64.to_le_bytes()[i], 8..16 => at * 90 + i as u8, _ => 40 }) };
    let blocks = [0, 1, 0, 1, 2].map(block);
    let hash = |texels: &[u8; 64]| std::hash::BuildHasher::hash_one(&rustc_hash::FxBuildHasher, (*texels, [0u8; 16]));
    assert!(blocks.iter().all(|texels| hash(texels) == hash(&blocks[0])));
    let image = Image { width: 20, height: 4, rgba: (0..4).flat_map(|line| blocks.iter().flat_map(move |block| block[line * 16..][..16].to_vec())).collect() };
    let alone = blocks.map(|block| encode(&Image { width: 4, height: 4, rgba: block.to_vec() }, target(Format::Bc7)).unwrap().level);
    assert!(alone[0] != alone[1] && alone[1] != alone[2]);
    assert_eq!(encode(&image, target(Format::Bc7)).unwrap().level, alone.concat());
}

#[test]
fn a_level_of_more_blocks_than_are_held_against_each_other_is_each_block_s_own() {
    // The last is the first again.
    let texel = |at: u32| { let block = at / 4 % 4098; [(block % 64 * 4) as u8, (block / 64 * 3) as u8, 90, 255] };
    for (width, height) in [(4, 4 * 4099), (4 * 4099, 4)] {
        let image = Image { width, height, rgba: (0..width * height).flat_map(|at| texel(if width == 4 { at / 4 } else { at % width })).collect() };
        let draft = Target { quality: Quality::Draft, ..target(Format::Bc7) };
        let level = encode(&image, draft).unwrap().level;
        for block in [0, 1, 4095, 4096, 4098] {
            assert_eq!(level[block * 16..][..16], encode(&flat(4, 4, texel(block as u32 * 4)), draft).unwrap().level, "{width}x{height} block {block}");
        }
    }
}

#[test]
fn rects_out_of_order_apart_and_over_each_other_write_the_blocks_they_touch_alone() {
    let image = flat(28, 4, [90, 120, 150, 255]);
    let block = encode(&flat(4, 4, [90, 120, 150, 255]), target(Format::Bc7)).unwrap().level;
    let rect = |x, width| Rect { x, y: 1, width, height: 2 };
    let mut level = vec![7; 7 * 16];
    encode_regions(&image, target(Format::Bc7), &[rect(20, 4), rect(8, 5), rect(0, 4), rect(9, 2), rect(3, 0)], &mut level).unwrap();
    let written: Vec<bool> = level.chunks(16).map(|now| if now == block { true } else { assert_eq!(now, [7; 16]); false }).collect();
    assert_eq!(written, [true, false, true, true, false, true, false]);
}
