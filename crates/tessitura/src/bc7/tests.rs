// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(unsafe_code)]

use crate::tests::noise;

#[test]
fn the_fast_kernel_gives_the_plain_ones_texels_in_every_mode_and_for_a_block_of_none() {
    if !std::arch::is_x86_feature_detected!("avx2") {
        return;
    }
    const ACROSS: usize = 64;
    let mut blocks = noise(16 * ACROSS * 9 * 32);
    for (at, block) in blocks.as_chunks_mut::<16>().0.iter_mut().enumerate() {
        let mode = at % 9;
        block[0] = if mode == 8 { 0 } else { (block[0] | 1) << mode };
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
