// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! How fast this machine decodes and folds: `cargo run --release -p tessitura-encode --example speed`, for a picture made
//! here stored in every format, or with `-- <file.dds>...` for files of your own. The median of nine runs each.

use std::hint::black_box;
use std::time::Instant;

use tessitura::mips::{chain, picture_rules, Rule, Rules};
use tessitura::{Dds, Format, Image, InTurn, Pool, Runner, ViewMut};
use tessitura_encode::{encode, encodes, reduced, Quality, Target};

const SIDE: u32 = 4096;

fn median(mut work: impl FnMut()) -> f64 {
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

// Waves of a few lengths under a little noise: a block of it has ends that differ and weights of every size.
fn picture() -> Image {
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

fn stored(format: Format, picture: &Image) -> Vec<u8> {
    if format.unit().0 == 1 || !encodes(format) {
        return picture.rgba.iter().cycle().copied().take(format.bytes_for(SIDE, SIDE)).collect();
    }
    let mut opaque = picture.clone();
    opaque.rgba.chunks_exact_mut(4).for_each(|texel| texel[3] |= if format == Format::Bc1 { 255 } else { 0 });
    encode(&opaque, Target::for_image(format, Quality::Draft, &opaque)).expect("a format it encodes").level
}

fn decoding(name: &str, format: Format, width: u32, height: u32, level: &[u8], srgb: bool) {
    let texels = width as usize * height as usize;
    let mut kept = vec![0u8; texels * 4];
    let small = width.min(height).max(256).ilog2() - 256u32.ilog2();
    let each = [&InTurn as &dyn Runner, &Pool].map(|runner| {
        let decoded = |rgba: &mut [u8]| format.decode_into(level, ViewMut::of(width, height, rgba), runner).expect("it decodes");
        let into_kept = median(|| decoded(&mut kept));
        let into_new = median(|| decoded(black_box(&mut vec![0u8; texels * 4])));
        let folded = median(|| {
            black_box(reduced(format, width, height, level, &picture_rules(srgb), small, runner).expect("it folds"));
        });
        [texels as f64 / 1e6 / into_kept, texels as f64 / 1e6 / into_new, folded * 1e3]
    });
    let [kept, new, folded] = std::array::from_fn(|at| format!("{:.1} / {:.1}", each[0][at], each[1][at]));
    println!("{name:<12} {width}x{height}: kept buffer {kept}, new buffer {new}, small level {folded}");
}

fn main() {
    println!("million texels a second, one thread / every core; small level in ms");
    let files: Vec<String> = std::env::args().skip(1).collect();
    for file in &files {
        let bytes = std::fs::read(file).expect("the file is read");
        let dds = Dds::read(&bytes).expect("a DDS");
        decoding(&format!("{:?}", dds.format()), dds.format(), dds.width(), dds.height(), dds.level(0).expect("its top level"), dds.is_srgb());
    }
    if !files.is_empty() {
        return;
    }
    let picture = picture();
    for format in Format::ALL {
        decoding(&format!("{format:?}"), format, SIDE, SIDE, &stored(format, &picture), true);
    }
    println!("from {SIDE}x{SIDE} by a rule, in ms, one thread / every core: every level below; the level of 256 alone");
    let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().expect("a pool of one");
    use Rule::{Average, Coverage, Cut, Linear, Majority, Normal, Opacity};
    for channels in [
        [Average; 4],
        [Linear, Linear, Linear, Average],
        [Linear, Linear, Linear, Opacity],
        [Linear, Linear, Linear, Coverage(128)],
        [Linear, Linear, Linear, Cut],
        [Normal, Normal, Average, Average],
        [Majority; 4],
    ] {
        let mut made = || {
            median(|| {
                black_box(chain(picture.view(), &Rules { channels }, u32::MAX));
            }) * 1e3
        };
        let levels = (one.install(&mut made), made());
        let straight = [&InTurn as &dyn Runner, &Pool].map(|runner| {
            median(|| {
                black_box(reduced(Format::Rgba8, SIDE, SIDE, &picture.rgba, &Rules { channels }, 4, runner).expect("it folds"));
            }) * 1e3
        });
        println!("{channels:?}: {:.1} / {:.1}; {:.1} / {:.1}", levels.0, levels.1, straight[0], straight[1]);
    }
}
