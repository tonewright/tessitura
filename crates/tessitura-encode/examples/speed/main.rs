// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! How fast this machine decodes and folds: `cargo run --release -p tessitura-encode --example speed`, for a picture made
//! here stored in every format, or with `-- <file.dds>...` for files of your own, their levels below the top made and encoded
//! as well. The median of nine runs each.

use std::hint::black_box;

use tessitura::mips::{chain, picture_rules, reduced, Rule, Rules};
use tessitura::{decode, Dds, Format, InTurn, Pool, Runner, ViewMut};
use tessitura_encode::{encode_levels, encodes, Quality, Target};

mod picture;
use picture::{median, picture, stored, SIDE};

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

fn encoding(dds: &Dds) {
    let top = decode(dds, 0).expect("it decodes");
    let took = [Quality::Draft, Quality::Basic].map(|quality| {
        median(|| {
            let below = chain(top.view(), &picture_rules(dds.is_srgb()), u32::MAX);
            let levels: Vec<_> = below.iter().map(|level| (level, Target { punched: true, ..Target::for_image(dds.format(), quality, level) })).collect();
            black_box(encode_levels(&levels, None).ok());
        }) * 1e3
    });
    println!("  every level below, made and encoded on every core: draft {:.0} ms, basic {:.0} ms", took[0], took[1]);
}

fn main() {
    println!("million texels a second, one thread / every core; small level in ms");
    let files: Vec<String> = std::env::args().skip(1).collect();
    for file in &files {
        let bytes = std::fs::read(file).expect("the file is read");
        let dds = Dds::read(&bytes).expect("a DDS");
        decoding(&format!("{:?}", dds.format()), dds.format(), dds.width(), dds.height(), dds.level(0).expect("its top level"), dds.is_srgb());
        if encodes(dds.format()) {
            encoding(&dds);
        }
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
        let made = || {
            median(|| {
                black_box(chain(picture.view(), &Rules { channels }, u32::MAX));
            }) * 1e3
        };
        let levels = (one.install(made), made());
        let straight = [&InTurn as &dyn Runner, &Pool].map(|runner| {
            median(|| {
                black_box(reduced(Format::Rgba8, SIDE, SIDE, &picture.rgba, &Rules { channels }, 4, runner).expect("it folds"));
            }) * 1e3
        });
        println!("{channels:?}: {:.1} / {:.1}; {:.1} / {:.1}", levels.0, levels.1, straight[0], straight[1]);
    }
}
