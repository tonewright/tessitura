// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_punched_block_clears_its_clear_texels_and_keeps_the_rest_at_their_mean() {
    let texels: Texels = std::array::from_fn(|i| match i % 5 {
        0 => [9, 9, 9, 0],
        1 | 3 => [200, 40, 60, 255],
        _ => [100, 140, 160, 255],
    });
    let back = crate::Format::Bc1.decode_block(&bc1_punched(&texels));
    for (made, shipped) in back.iter().zip(&texels) {
        assert_eq!(made[3], shipped[3]);
        assert!(shipped[3] == 0 || [150u8, 90, 110].iter().zip(made).all(|(want, got)| want.abs_diff(*got) <= 4), "{made:?}");
    }
    let clear = crate::Format::Bc1.decode_block(&bc1_punched(&[[9, 9, 9, 0]; 16]));
    assert!(clear.iter().all(|t| t[3] == 0));
}

#[test]
fn a_block_of_one_colour_keeps_it_and_clears_the_texels_its_bits_name() {
    let back = crate::Format::Bc1.decode_block(&bc1_one_colour([100, 150, 200], 0b1000_0000_0100_0010));
    for (i, made) in back.iter().enumerate() {
        let clear = [1, 6, 15].contains(&i);
        assert_eq!(made[3], if clear { 0 } else { 255 }, "texel {i}");
        assert!(clear || [100u8, 150, 200].iter().zip(made).all(|(want, got)| want.abs_diff(*got) <= 4), "{made:?}");
    }
}
