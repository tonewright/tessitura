// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The picture the speed of a decoder is measured on, and how it is timed.

use std::time::Instant;

use tessitura::{Format, Image};
use tessitura_encode::{encode, encodes, Quality, Target};

/// Its side in texels.
pub const SIDE: u32 = 4096;

/// The middle of nine runs, in seconds.
pub fn median(mut work: impl FnMut()) -> f64 {
    let mut took: Vec<f64> = (0..9)
        .map(|_| {
            let from = Instant::now();
            work();
            from.elapsed().as_secs_f64()
        })
        .collect();
    took.sort_by(f64::total_cmp);
    took[4]
}

/// Waves of a few lengths under a little noise: a block of it has ends that differ and weights of every size.
pub fn picture() -> Image {
    let mut seed = 0x9e37_79b9u32;
    let texel = |at: u32| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let (x, y) = ((at % SIDE) as f32, (at / SIDE) as f32);
        let wave = |phase: f32| 128.0 + 70.0 * (x / 37.0 + phase).sin() * (y / 53.0 - phase).cos() + 40.0 * (x / 11.0 + y / 90.0 * phase).sin();
        [0.0, 1.0, 2.0, 0.5].map(|phase| (wave(phase) + (seed % 9) as f32 - 4.0) as u8)
    };
    Image { width: SIDE, height: SIDE, rgba: (0..SIDE * SIDE).flat_map(texel).collect() }
}

/// The picture as a level of `format`: encoded where a format is encoded here, else its bytes taken as the format's own.
pub fn stored(format: Format, picture: &Image) -> Vec<u8> {
    if format.unit().0 == 1 || !encodes(format) {
        return picture.rgba.iter().cycle().copied().take(format.bytes_for(SIDE, SIDE)).collect();
    }
    let mut opaque = picture.clone();
    opaque.rgba.chunks_exact_mut(4).for_each(|texel| texel[3] |= if format == Format::Bc1 { 255 } else { 0 });
    encode(&opaque, Target::for_image(format, Quality::Draft, &opaque)).expect("a format it encodes").level
}
