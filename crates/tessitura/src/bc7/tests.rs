// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(unsafe_code)]

use crate::tests::noise;

#[test]
fn the_fast_kernel_gives_the_plain_ones_texels_in_every_mode_for_a_block_of_none_and_for_one_met_again() {
    if !std::arch::is_x86_feature_detected!("avx2") {
        return;
    }
    const ACROSS: usize = 64;
    let mut blocks = noise(16 * ACROSS * 9 * 32);
    for (at, block) in blocks.as_chunks_mut::<16>().0.iter_mut().enumerate() {
        let mode = at % 9;
        block[0] = if mode == 8 { 0 } else { (block[0] | 1) << mode };
        // A block of no mode has bits past its first byte or none at all.
        *block = if at % 27 == 8 { [0; 16] } else { *block };
    }
    for at in (5..blocks.len() / 16).step_by(5) {
        blocks.copy_within(at * 16 - 16..at * 16, at * 16);
        // Or all but a bit of it, which may be any.
        blocks[at * 16 + at / 10 % 16] ^= if at % 2 == 0 { 1 << (at / 160 % 8) } else { 0 };
    }
    for row in blocks.as_chunks::<16>().0.as_chunks::<ACROSS>().0 {
        let pitch = ACROSS * 16 + 8;
        let [mut fast, mut plain] = [(); 2].map(|()| vec![0xAA; pitch * 4]);
        // SAFETY: AVX2 was asked for above.
        unsafe { super::avx2::row(row, &mut fast, pitch) };
        super::plain(row, &mut plain, pitch);
        for (at, block) in row.iter().enumerate() {
            let texels = |out: &[u8]| (0..4).map(|line| out[line * pitch + at * 16..][..16].to_vec()).collect::<Vec<_>>();
            assert_eq!(texels(&fast), texels(&plain), "{block:02x?}");
        }
        assert_eq!(fast, plain, "past the blocks");
    }
}
