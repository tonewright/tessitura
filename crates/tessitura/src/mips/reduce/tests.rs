// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use tessitura::mips::{chain, Rule};
use tessitura::{Format, Image, InTurn, Pool};

use super::*;
use crate::{encode, Quality, Target};

fn quilt(side: u32) -> Image {
    let rgba = (0..side * side).flat_map(|i| [(i % 251) as u8, (i * 7 % 253) as u8, (i / side) as u8 * 3, 255]).collect();
    Image { width: side, height: side, rgba }
}

#[test]
fn a_level_built_straight_from_the_top_is_the_chains_within_rounding_an_odd_tail_folded_into_the_last_texel() {
    let rules = Rules { channels: [Rule::Average; 4] };
    for (side, levels) in [(16, 5u32), (6, 3)] {
        let top = quilt(side);
        let chained = chain(top.view(), &rules, levels);
        for level in 1..levels {
            let straight = reduced(Format::Rgba8, side, side, &top.rgba, &rules, level, &InTurn).unwrap();
            let built = &chained[level as usize - 1];
            assert_eq!((straight.width, straight.height), (built.width, built.height));
            assert!(straight.rgba.iter().zip(&built.rgba).all(|(a, b)| a.abs_diff(*b) <= 1), "{side} level {level}");
        }
    }
}

#[test]
fn blocks_are_decoded_where_they_lie_and_a_category_keeps_a_value_it_holds() {
    let mut top = Image { width: 8, height: 4, rgba: [40, 0, 0, 255].repeat(32) };
    for x in 4..8 {
        for y in 0..4 {
            top.rgba[(y * 8 + x) * 4] = 200;
        }
    }
    let level = encode(&top, Target { format: Format::Bc7, quality: Quality::Basic, opaque: true, exact: [true, false, false, false], punched: false, coarse: false }).unwrap().level;
    let rules = Rules { channels: [Rule::Majority, Rule::Average, Rule::Average, Rule::Average] };
    let halved = reduced(Format::Bc7, 8, 4, &level, &rules, 2, &InTurn).unwrap();
    assert_eq!((halved.width, halved.height), (2, 1));
    assert_eq!((halved.rgba[0], halved.rgba[4]), (40, 200));
    assert!(reduced(Format::Bc7, 8, 4, &level[..8], &rules, 1, &InTurn).is_err());
}

#[test]
fn a_level_reduced_from_stored_blocks_reads_them_as_the_decode_does_whoever_runs_the_bands() {
    let rules = Rules { channels: [Rule::Majority, Rule::Average, Rule::Linear, Rule::Average] };
    for format in [Format::Bc1, Format::Bc2, Format::Bc3, Format::Bc4, Format::Bc5, Format::Bc6h, Format::Bc7] {
        for (width, height) in [(12, 8), (11, 22)] {
            let top: Vec<u8> = (0..format.bytes_for(width, height)).map(|i| (i * 7919 % 251) as u8).collect();
            let decoded = format.decode(&top, width, height).unwrap();
            for level in 0..5 {
                let from_texels = reduced(Format::Rgba8, width, height, &decoded.rgba, &rules, level, &InTurn).unwrap();
                for runner in [&InTurn as &dyn Runner, &Pool] {
                    assert_eq!(reduced(format, width, height, &top, &rules, level, runner).unwrap(), from_texels, "{format:?} {width}x{height} level {level}");
                }
            }
            assert_eq!(reduced(format, width, height, &top, &Rules { channels: [Rule::Majority; 4] }, 0, &InTurn).unwrap(), decoded);
        }
    }
}
