// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::mips::{chain, Rule};
use crate::runner::lent;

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
fn a_category_keeps_a_value_it_holds_and_a_level_cut_short_or_of_no_size_is_refused() {
    let top: Vec<u8> = (0..32).flat_map(|at| [if at % 8 < 4 { 40 } else { 200 }, 0, 0, 255]).collect();
    let rules = Rules { channels: [Rule::Majority, Rule::Average, Rule::Average, Rule::Average] };
    let halved = reduced(Format::Rgba8, 8, 4, &top, &rules, 2, &InTurn).unwrap();
    assert_eq!((halved.width, halved.height, halved.rgba[0], halved.rgba[4]), (2, 1, 40, 200));
    assert_eq!(reduced(Format::Bc7, 8, 4, &top[..8], &rules, 1, &InTurn), Err(Refusal::Truncated { wanted: 32, found: 8 }));
    assert_eq!(reduced(Format::Bc7, 0, 4, &top, &rules, 1, &InTurn), Err(Refusal::Empty));
}

#[test]
fn the_top_itself_is_its_texels_each_folded_alone() {
    let top = crate::tests::noise(9 * 7 * 4);
    for channels in [[Rule::Linear, Rule::Average, Rule::Majority, Rule::Opacity], [Rule::Normal, Rule::Normal, Rule::Average, Rule::Cut]] {
        let (rules, texels) = (Rules { channels }, top.as_chunks::<4>().0);
        let alone: Vec<u8> = texels.iter().flat_map(|texel| Fold::new(&rules).texel(&[*texel])).collect();
        assert_eq!(reduced(Format::Rgba8, 9, 7, &top, &rules, 0, &InTurn).unwrap().rgba, alone, "{channels:?}");
    }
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
                for runner in [&InTurn as &dyn Runner, lent().0] {
                    assert_eq!(reduced(format, width, height, &top, &rules, level, runner).unwrap(), from_texels, "{format:?} {width}x{height} level {level}");
                }
            }
            assert_eq!(reduced(format, width, height, &top, &Rules { channels: [Rule::Majority; 4] }, 0, &InTurn).unwrap(), decoded);
        }
    }
}
