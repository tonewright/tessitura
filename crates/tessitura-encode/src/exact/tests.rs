// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn mode_5_holds_an_exact_channel_whose_values_lie_on_the_grid_between_two_and_refuses_one_off_it() {
    let alpha = [false, false, false, true];
    let texels: Texels = std::array::from_fn(|at| [(at * 17) as u8, 255 - (at * 13) as u8, (at * 29 % 256) as u8, [102, 111, 120, 129][at % 4]]);
    let block = mode5(&texels, alpha).unwrap();
    assert!(holds(Format::Bc7, &block, &texels, alpha));
    let mut off = texels;
    off[5][3] = 115;
    assert_eq!(mode5(&off, alpha), None);
}
