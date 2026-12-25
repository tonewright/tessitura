// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#[cfg(target_arch = "x86_64")]
mod avx2;
pub mod shapes;

#[allow(unsafe_code)]
pub(crate) fn row(blocks: &[u8], out: &mut [u8], pitch: usize) {
    let blocks = blocks.as_chunks().0;
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        // SAFETY: the processor has AVX2, which is all the call asks for.
        return unsafe { avx2::row(blocks, out, pitch) };
    }
    plain(blocks, out, pitch);
}

fn plain(blocks: &[[u8; 16]], out: &mut [u8], pitch: usize) {
    for (at, block) in blocks.iter().enumerate() {
        bcdec_rs::bc7(block, &mut out[at * 16..], pitch);
    }
}

#[cfg(all(test, target_arch = "x86_64"))]
mod tests;
