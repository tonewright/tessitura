// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! How fast each DDS file named decodes and folds to its level of 256 texels, on one thread and on every core:
//! `cargo run --release -p tessitura-encode --example speed -- <file.dds>...`. The median of nine runs, each file's top level.

use std::hint::black_box;
use std::time::Instant;

use tessitura::mips::picture_rules;
use tessitura::{Dds, InTurn, Pool, Runner, ViewMut};
use tessitura_encode::reduced;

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

fn main() {
    println!("million texels a second, one thread / every core; small level in ms");
    for file in std::env::args().skip(1) {
        let bytes = std::fs::read(&file).expect("the file is read");
        let dds = Dds::read(&bytes).expect("a DDS");
        let (width, height, level) = (dds.width(), dds.height(), dds.level(0).expect("its top level"));
        let texels = width as usize * height as usize;
        let mut kept = vec![0u8; texels * 4];
        let small = width.min(height).max(256).ilog2() - 256u32.ilog2();
        let each = [&InTurn as &dyn Runner, &Pool].map(|runner| {
            let decoded = |rgba: &mut [u8]| dds.format().decode_into(level, ViewMut::of(width, height, rgba), runner).expect("it decodes");
            let into_kept = median(|| decoded(&mut kept));
            let into_new = median(|| decoded(black_box(&mut vec![0u8; texels * 4])));
            let folded = median(|| {
                black_box(reduced(dds.format(), width, height, level, &picture_rules(dds.is_srgb()), small, runner).expect("it folds"));
            });
            [texels as f64 / 1e6 / into_kept, texels as f64 / 1e6 / into_new, folded * 1e3]
        });
        let [kept, new, folded] = std::array::from_fn(|at| format!("{:.1} / {:.1}", each[0][at], each[1][at]));
        println!("{:?} {width}x{height}: kept buffer {kept}, new buffer {new}, small level {folded}", dds.format());
    }
}
