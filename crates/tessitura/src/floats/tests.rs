// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::tests::noise;

#[test]
fn every_half_float_and_small_float_decodes_in_a_long_run_as_it_does_alone() {
    let every: Vec<u16> = (0..=u16::MAX).chain(0..7 * 4).collect();
    let texels: Vec<[u8; 8]> = every.as_chunks::<4>().0.iter().map(|four| std::array::from_fn(|at| four[at / 2].to_le_bytes()[at % 2])).collect();
    let mut out = vec![[0; 4]; texels.len()];
    halves(&texels, &mut out);
    assert!(out.as_flattened().iter().zip(&every).all(|(got, half)| *got == unit_byte(dxgi_family::half(*half))));

    let small = (0..1u32 << 11).map(|bits| (bits | bits << 11 | bits << 22).to_le_bytes());
    let texels: Vec<[u8; 4]> = small.chain(noise(4 * 1003).as_chunks::<4>().0.iter().copied()).collect();
    let mut out = vec![[0; 4]; texels.len()];
    packed(&texels, &mut out);
    assert!(out.iter().zip(&texels).all(|(got, texel)| *got == unpacked(u32::from_le_bytes(*texel))));
}
