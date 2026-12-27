// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn image(width: u32, height: u32, texels: &[[u8; 4]]) -> Image {
    Image { width, height, rgba: texels.concat() }
}

fn rules(channels: [Rule; 4]) -> Rules {
    Rules { channels }
}

#[test]
fn srgb_colour_is_averaged_in_linear_light_and_alpha_is_not() {
    let top = image(2, 2, &[[0, 0, 0, 0], [255, 255, 255, 255], [0, 0, 0, 0], [255, 255, 255, 255]]);
    let level = &chain(top.view(), &rules([Rule::Linear, Rule::Linear, Rule::Linear, Rule::Average]), 2)[0];
    assert_eq!(level.rgba, vec![188, 188, 188, 128]);
    let linear = &chain(top.view(), &rules([Rule::Average; 4]), 2)[0];
    assert_eq!(linear.rgba[0], 128);
}

#[test]
fn colour_is_weighted_by_how_much_shows_and_is_the_plain_mean_where_nothing_does() {
    let shown = rules([Rule::Linear, Rule::Average, Rule::Average, Rule::Opacity]);
    let top = image(2, 2, &[[255, 0, 0, 255], [0, 0, 255, 0], [255, 0, 0, 255], [0, 0, 255, 0]]);
    assert_eq!(chain(top.view(), &shown, 2)[0].rgba, vec![255, 0, 0, 128]);
    let hidden = image(2, 1, &[[255, 0, 0, 0], [0, 0, 255, 0]]);
    assert_eq!(chain(hidden.view(), &shown, 2)[0].rgba, vec![188, 0, 128, 0]);
}

#[test]
fn a_category_takes_a_value_some_texel_holds() {
    let top = image(2, 2, &[[10, 4, 0, 0], [30, 4, 0, 0], [10, 8, 0, 0], [20, 8, 0, 0]]);
    let level = &chain(top.view(), &rules([Rule::Majority; 4]), 2)[0];
    assert_eq!(&level.rgba[..2], &[10, 4]);
}

#[test]
fn normals_are_averaged_as_vectors_and_renormalised() {
    let top = image(2, 1, &[[230, 128, 0, 0], [25, 128, 0, 0]]);
    let level = &chain(top.view(), &rules([Rule::Normal, Rule::Normal, Rule::Average, Rule::Average]), 2)[0];
    assert!(level.rgba[0].abs_diff(128) <= 1 && level.rgba[1].abs_diff(128) <= 1, "{:?}", &level.rgba[..2]);
    let tilted = image(2, 1, &[[200, 128, 0, 0], [200, 128, 0, 0]]);
    let kept = &chain(tilted.view(), &rules([Rule::Normal, Rule::Normal, Rule::Average, Rule::Average]), 2)[0];
    assert!(kept.rgba[0].abs_diff(200) <= 1, "{}", kept.rgba[0]);
}

#[test]
fn coverage_at_the_threshold_holds_down_the_chain() {
    let texels: Vec<[u8; 4]> = (0u32..256)
        .map(|i| {
            let h = i.wrapping_mul(2_654_435_761) >> 24;
            [0, 0, 0, if h % 8 == 0 { 255 } else { (h % 60) as u8 }]
        })
        .collect();
    let top = image(16, 16, &texels);
    let share = |level: &Image| {
        level.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] >= 128).count() as f32 / (level.rgba.len() / 4) as f32
    };
    let opaque = rules([Rule::Average, Rule::Average, Rule::Average, Rule::Coverage(128)]);
    for level in chain(top.view(), &opaque, 3) {
        assert!((share(&level) - share(&top)).abs() < 0.07, "{} of {}", share(&level), share(&top));
    }
    let plain = chain(top.view(), &rules([Rule::Average; 4]), 3);
    assert_eq!(share(&plain[1]), 0.0);
}

#[test]
fn a_cut_is_on_or_off_at_every_level_and_a_share_even_at_a_level_holds_below_it() {
    let kept = |x: u32, y: u32| x < 16 || (x % 4, y % 4) == (0, 0) || (x % 4, y % 4) == (2, 1);
    let texels: Vec<[u8; 4]> = (0u32..1024).map(|i| [0, 0, 0, if kept(i % 32, i / 32) { 255 } else { 0 }]).collect();
    let levels = chain(image(32, 32, &texels).view(), &rules([Rule::Average, Rule::Average, Rule::Average, Rule::Cut]), 4);
    let share = |level: &Image| {
        let side = level.width as usize;
        assert!(level.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 0 || p[3] == 255));
        assert!((0..side).all(|y| (0..side / 2).all(|x| level.rgba[(y * side + x) * 4 + 3] == 255)));
        let right = (0..side).flat_map(|y| (side / 2..side).map(move |x| (y * side + x) * 4 + 3));
        right.clone().filter(|&at| level.rgba[at] == 255).count() as f32 / right.count() as f32
    };
    share(&levels[0]);
    assert_eq!((share(&levels[1]), share(&levels[2])), (0.125, 0.125));
}

#[test]
fn a_finished_cut_keeps_each_share_to_a_sixteenth_of_a_four_by_four_square() {
    for (share, kept) in [(0, 0), (32, 2), (128, 8), (240, 15), (255, 16)] {
        let mut level = image(4, 4, &[[0, 0, 0, share]; 16]);
        finished(&mut level, &rules([Rule::Average, Rule::Average, Rule::Average, Rule::Cut]), 0, 0);
        assert_eq!(level.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).count(), kept, "{share}");
        assert!(level.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 0 || p[3] == 255));
    }
}

#[test]
fn sides_halve_rounded_down_an_odd_last_column_folded_into_the_last_texel_and_the_chain_stops_at_one_texel_or_at_the_count() {
    let top = image(8, 4, &[[1, 2, 3, 4]; 32]);
    let sides = |levels: Vec<Image>| levels.iter().map(|l| (l.width, l.height)).collect::<Vec<_>>();
    assert_eq!(sides(chain(top.view(), &rules([Rule::Average; 4]), 10)), vec![(4, 2), (2, 1), (1, 1)]);
    assert_eq!(sides(chain(top.view(), &rules([Rule::Average; 4]), 2)), vec![(4, 2)]);
    let odd = image(3, 1, &[[0, 0, 0, 0], [100, 0, 0, 0], [200, 0, 0, 0]]);
    assert_eq!(chain(odd.view(), &rules([Rule::Average; 4]), 2)[0].rgba, vec![100, 0, 0, 0]);
}

#[test]
fn a_rect_of_the_level_below_is_folded_from_the_level_above_as_it_is() {
    let above = image(4, 2, &[[0, 0, 0, 255], [100, 0, 0, 255], [10, 0, 0, 0], [30, 0, 0, 0], [0, 0, 0, 0], [100, 0, 0, 0], [10, 0, 0, 0], [30, 0, 0, 0]]);
    let rules = rules([Rule::Average, Rule::Average, Rule::Average, Rule::Coverage(128)]);
    let whole = &chain(above.view(), &rules, 2)[0];
    let right = halved(above.view(), &rules, Rect { x: 1, y: 0, width: 1, height: 1 });
    assert_eq!(right.rgba, vec![20, 0, 0, 0]);
    assert_eq!(&whole.rgba[4..8], &right.rgba[..]);
    let left = halved(above.view(), &rules, Rect { x: 0, y: 0, width: 1, height: 1 });
    assert_eq!((left.rgba[0], left.rgba[3] >= 128), (50, true));
    let shares: Vec<[u8; 4]> = (0u32..64).map(|i| [0, 0, 0, if (i % 8 + i / 8 * 3) % 4 < 2 { 255 } else { 0 }]).collect();
    let cut = super::Rules { channels: [Rule::Average, Rule::Average, Rule::Average, Rule::Cut] };
    let above = image(8, 8, &shares);
    let whole = &chain(above.view(), &cut, 2)[0];
    let inner = halved(above.view(), &cut, Rect { x: 1, y: 1, width: 2, height: 2 });
    let at = |x: usize, y: usize| whole.rgba[(y * 4 + x) * 4 + 3];
    assert_eq!(inner.rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect::<Vec<_>>(), [at(1, 1), at(2, 1), at(1, 2), at(2, 2)]);
}

#[test]
fn a_texture_with_no_mips_is_halved_to_the_size_asked_for() {
    let (width, height) = (2049u32, 1025u32);
    let pixels: Vec<u8> = (0..width * height).flat_map(|p| [(p % 256) as u8, 0, 255, 255]).collect();
    let dds = crate::write_dds(28, width, height, &[&pixels]).unwrap();
    let image = small(&dds, 512).unwrap();
    assert_eq!((image.width, image.height), (1024, 512));
    assert_eq!(&image.rgba[..8], &[1, 0, 255, 255, 3, 0, 255, 255]);
}

#[test]
fn a_small_picture_read_through_a_fetch_asks_for_the_one_level_it_decodes_and_is_the_whole_file_s() {
    let chained = crate::write_dds(29, 8, 8, &[&[200, 0, 0, 255].repeat(64), &[0, 90, 200, 255].repeat(16)]).unwrap();
    let mut asked = Vec::new();
    let header = crate::Header::read(&chained).unwrap();
    let read = small_read(&header, 4, |range| {
        asked.push(range.clone());
        chained.get(range)
    });
    assert_eq!((read, asked), (small(&chained, 4), vec![header.range_of(1).unwrap()]));
}

#[test]
fn a_glance_reads_the_smallest_level_large_enough() {
    let chained = crate::write_dds(28, 8, 8, &[&[200, 0, 0, 0].repeat(64), &[0, 0, 200, 0].repeat(16)]).unwrap();
    let header = crate::Header::read(&chained).unwrap();
    let level = glance(&header, 4, |range| chained.get(range).map(<[u8]>::to_vec)).unwrap();
    assert_eq!((level.width, level.height, &level.rgba[..4]), (4, 4, &[0, 0, 200, 0][..]));
}

#[test]
fn a_glance_at_a_chainless_texture_reads_a_spread_of_it_in_its_shape() {
    let (width, height) = (64u32, 32u32);
    let pixels: Vec<u8> = (0..width * height).flat_map(|p| [(p % width * 4) as u8, 0, 0, 255]).collect();
    let chainless = crate::write_dds(28, width, height, &[&pixels]).unwrap();
    let header = crate::Header::read(&chainless).unwrap();
    let twice = glance(&header, 16, |range| chainless.get(range).map(<[u8]>::to_vec)).unwrap();
    assert_eq!((twice.width, twice.height, &twice.rgba[4..8]), (32, 16, &[8, 0, 0, 255][..]));
    let mut read = 0;
    let look = glance(&header, 8, |range| {
        read += range.len();
        chainless.get(range).map(<[u8]>::to_vec)
    })
    .unwrap();
    assert_eq!((look.width, look.height), (16, 8));
    assert_eq!(&look.rgba[4..8], &[16, 0, 0, 255]);
    assert!(read < pixels.len() / 2, "{read} of {} bytes read", pixels.len());
}

#[test]
fn a_level_is_every_square_above_it_folded_by_each_rule() {
    // Noise, few values beside it, and texels all alike but here and there: white, then none.
    let few: Vec<u8> = crate::tests::noise(62 * 34 * 4).iter().enumerate().map(|(at, v)| match at / 512 {
        4 | 5 if at % 111 > 3 => 255,
        6 | 7 if at % 111 > 3 => 0,
        _ if at % 16 < 8 => v % 3,
        _ => *v,
    }).collect();
    for channels in [
        [Rule::Average; 4],
        [Rule::Majority; 4],
        [Rule::Linear, Rule::Linear, Rule::Linear, Rule::Opacity],
        [Rule::Normal, Rule::Normal, Rule::Linear, Rule::Average],
        [Rule::Average, Rule::Linear, Rule::Majority, Rule::Coverage(1)],
        [Rule::Linear, Rule::Average, Rule::Majority, Rule::Opacity],
        [Rule::Normal, Rule::Majority, Rule::Normal, Rule::Normal],
        [Rule::Opacity, Rule::Linear, Rule::Linear, Rule::Normal],
    ] {
        for (width, height) in [(62, 34), (61, 33), (31, 1), (1, 31), (2, 2), (3, 3)] {
            let above = Image { width, height, rgba: few[..(width * height * 4) as usize].to_vec() };
            let (fold, level) = (Fold::new(&rules(channels)), halve(above.view(), &rules(channels)));
            for (at, got) in level.pixels().enumerate() {
                let (texels, count) = footprint(above.view(), at % level.width as usize, at / level.width as usize);
                assert_eq!(got, fold.texel(&texels[..count]), "{channels:?} {width}x{height} at {at}");
            }
            for (y, row) in level.rgba.chunks_exact(level.width as usize * 4).enumerate().filter(|_| width == 62) {
                let line = |y: usize| above.rgba[y * 62 * 4..][..62 * 4].as_chunks::<8>().0;
                let mut plain = [[0; 4]; 31];
                fold.plain(line(2 * y), line(2 * y + 1), &mut plain);
                assert_eq!(plain.as_flattened(), row, "{channels:?} by the plain twin, row {y}");
            }
            if !channels.contains(&Rule::Coverage(1)) && level.width > 2 && level.height > 2 {
                let rect = Rect { x: 1, y: 1, width: level.width - 1, height: level.height - 1 };
                let part: Vec<u8> = level.rgba.chunks_exact(level.width as usize * 4).skip(1).flat_map(|row| row[4..].to_vec()).collect();
                assert_eq!(halved(above.view(), &rules(channels), rect).rgba, part, "{channels:?} {width}x{height}");
            }
        }
    }
}

#[test]
fn a_row_folds_each_texel_by_every_rule_as_the_samples_under_it_do_the_last_from_all_that_is_left() {
    let above = crate::tests::noise(512 * 512 * 4);
    let texels = above.as_chunks::<4>().0;
    for channels in [
        [Rule::Linear, Rule::Average, Rule::Coverage(128), Rule::Cut],
        [Rule::Linear, Rule::Average, Rule::Linear, Rule::Opacity],
        [Rule::Normal, Rule::Normal, Rule::Average, Rule::Majority],
    ] {
        let fold = Fold::new(&rules(channels));
        for (width, tall, side) in [(18, 2, 2), (19, 2, 2), (19, 3, 2), (19, 6, 1), (19, 6, 4), (19, 6, 32), (512, 512, 512)] {
            let wide = (width / side).max(1);
            let mut out = vec![0; wide * 4];
            fold.row(&above[..width * tall * 4], width, side, &mut out);
            for (x, got) in out.as_chunks::<4>().0.iter().enumerate() {
                let to = if x + 1 == wide { width } else { (x + 1) * side };
                let samples: Vec<_> = (0..tall).flat_map(|y| texels[y * width + x * side..y * width + to].to_vec()).collect();
                assert_eq!(*got, fold.texel(&samples), "{channels:?} {side} at {x}");
            }
        }
    }
}

#[test]
fn a_row_of_fewer_texels_than_its_squares_folds_all_that_is_left_into_the_last() {
    let above = crate::tests::noise(10 * 2 * 4);
    let (fold, mut out) = (Fold::new(&rules([Rule::Average, Rule::Linear, Rule::Average, Rule::Average])), [0; 4 * 4]);
    fold.row(&above, 10, 2, &mut out);
    let left: Vec<[u8; 4]> = above.chunks_exact(40).flat_map(|line| line[6 * 4..].as_chunks::<4>().0.to_vec()).collect();
    assert_eq!(out[12..], fold.texel(&left));
}
