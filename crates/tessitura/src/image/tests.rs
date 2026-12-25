// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_single_channel_image_declares_one_byte_a_pixel() {
    let grey = Shape { width: 2048, height: 2048, grey: true, srgb: false };
    assert_eq!(grey.row_pitch(), 2048);
    let colour = Shape { width: 64, height: 64, grey: false, srgb: false };
    assert_eq!(colour.row_pitch(), 64 * 4);
}

fn a_png(colour: png::ColorType, width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(colour);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(pixels).unwrap();
    file
}

#[test]
fn a_greyscale_image_decodes_to_exactly_its_declared_size() {
    let file = a_png(png::ColorType::Grayscale, 8, 4, &[0, 16, 32, 48, 64, 0, 0, 0].repeat(4));
    let shape = shape_of(Kind::Png, &file).unwrap();
    assert_eq!((shape.width, shape.height, shape.grey), (8, 4, true));
    let pixels = pixels_of(Kind::Png, &file).unwrap();
    assert_eq!(pixels.len(), shape.row_pitch() as usize * shape.height as usize);
    assert_eq!(&pixels[..5], &[0, 16, 32, 48, 64]);
}

#[test]
fn a_sixteen_bit_grey_and_alpha_image_and_a_grey_one_with_a_transparent_shade_read_as_8_bit_rgba() {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, 2, 1);
    encoder.set_color(png::ColorType::GrayscaleAlpha);
    encoder.set_depth(png::BitDepth::Sixteen);
    encoder.write_header().unwrap().write_image_data(&[0x80, 0x00, 0xff, 0xff, 0x10, 0x00, 0x00, 0x00]).unwrap();
    assert_eq!(image_of(Kind::Png, &file).unwrap().rgba, [0x80, 0x80, 0x80, 0xff, 0x10, 0x10, 0x10, 0]);
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, 2, 1);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_trns(vec![0, 0x80]);
    encoder.write_header().unwrap().write_image_data(&[0x80, 0x10]).unwrap();
    assert!(!shape_of(Kind::Png, &file).unwrap().grey);
    assert_eq!(image_of(Kind::Png, &file).unwrap().rgba, [0x80, 0x80, 0x80, 0, 0x10, 0x10, 0x10, 0xff]);
}

#[test]
fn a_colour_image_becomes_four_bytes_a_pixel_under_a_full_alpha() {
    let file = a_png(png::ColorType::Rgb, 2, 1, &[1, 2, 3, 4, 5, 6]);
    let shape = shape_of(Kind::Png, &file).unwrap();
    assert!(!shape.grey);
    assert_eq!(pixels_of(Kind::Png, &file).unwrap(), vec![1, 2, 3, 255, 4, 5, 6, 255]);
    assert_eq!(pixels_of(Kind::Png, &a_png(png::ColorType::Rgb, 3, 3, &[9; 27])).unwrap(), [9, 9, 9, 255].repeat(9));
}

#[test]
fn a_grey_image_spreads_each_texel_over_its_colours() {
    let file = a_png(png::ColorType::Grayscale, 3, 1, &[7; 3]);
    assert_eq!(image_of(Kind::Png, &file).unwrap().rgba, [7, 7, 7, 255].repeat(3));
}

const A_WHITE_GREY_JPEG: [u8; 160] = [255,216,255,224,0,16,74,70,73,70,0,1,1,0,0,1,0,1,0,0,255,219,0,67,0,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,255,192,0,11,8,0,2,0,2,1,1,17,0,255,196,0,20,0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,10,255,196,0,20,16,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,255,218,0,8,1,1,0,0,63,0,127,15,255,217];
const A_RED_JPEG: [u8; 287] = [255,216,255,224,0,16,74,70,73,70,0,1,1,0,0,1,0,1,0,0,255,219,0,67,0,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,255,219,0,67,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,255,192,0,17,8,0,2,0,2,3,1,17,0,2,17,1,3,17,1,255,196,0,20,0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,9,255,196,0,20,16,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,255,196,0,21,1,1,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,9,10,255,196,0,20,17,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,255,218,0,12,3,1,0,2,17,3,17,0,63,0,35,197,250,240,31,255,217];

#[test]
fn a_jpeg_decodes_to_one_channel_or_four_as_its_components_say() {
    assert!(shape_of(Kind::Jpeg, &A_WHITE_GREY_JPEG).unwrap().grey);
    assert_eq!(pixels_of(Kind::Jpeg, &A_WHITE_GREY_JPEG).unwrap(), vec![255; 4]);
    assert!(!shape_of(Kind::Jpeg, &A_RED_JPEG).unwrap().grey);
    let red = pixels_of(Kind::Jpeg, &A_RED_JPEG).unwrap();
    assert_eq!(red.len(), 16);
    assert!(red.as_chunks::<4>().0.iter().all(|p| p[0] > 200 && p[1] < 60 && p[3] == 255), "{red:?}");
}

#[test]
fn an_indexed_image_is_expanded_to_colour() {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, 2, 1);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(vec![9, 8, 7, 6, 5, 4]);
    encoder.write_header().unwrap().write_image_data(&[0, 1]).unwrap();
    assert_eq!(pixels_of(Kind::Png, &file).unwrap(), vec![9, 8, 7, 255, 6, 5, 4, 255]);
}

#[test]
fn an_image_is_read_up_to_the_largest_side_a_texture_has_and_not_past_it() {
    let side = |width, height| {
        let image = crate::Image { width, height, rgba: vec![0; width as usize * height as usize * 4] };
        shape_of(Kind::Png, &png_of(&image).unwrap()).map(|shape| (shape.width, shape.height))
    };
    assert_eq!((side(16384, 1), side(1, 16384)), (Ok((16384, 1)), Ok((1, 16384))));
    assert_eq!((side(16385, 1), side(1, 16385)), (Err(Refusal::Side(16385)), Err(Refusal::Side(16385))));
}

#[test]
fn a_buffer_memory_cannot_hold_is_refused_and_any_other_is_zeroes() {
    assert_eq!((zeroed(0), zeroed(3)), (Ok(Vec::new()), Ok(vec![0; 3])));
    assert_eq!((zeroed(usize::MAX), zeroed(isize::MAX as usize)), (Err(Refusal::Memory(usize::MAX)), Err(Refusal::Memory(isize::MAX as usize))));
}

#[test]
fn bytes_that_are_not_an_image_are_refused_rather_than_guessed_at() {
    let why = |refused: Refusal| refused.to_string();
    assert!(why(shape_of(Kind::Png, b"DDS \0\0\0\0").unwrap_err()).starts_with("the PNG is not read: "));
    assert!(why(shape_of(Kind::Jpeg, b"not a jpeg at all").unwrap_err()).starts_with("the JPEG is not read: "));
    assert!(matches!(pixels_of(Kind::Png, &[]), Err(Refusal::Unread { kind: Kind::Png, .. })));
    assert!(matches!(pixels_of(Kind::Jpeg, &[]), Err(Refusal::Unread { kind: Kind::Jpeg, .. })));
    let short = crate::Image { width: 2, height: 2, rgba: vec![0; 15] };
    assert!(matches!(png_of(&short), Err(Refusal::Unwritten(_))));
}


#[test]
fn an_image_is_srgb_where_its_eight_bit_file_says_so_or_states_a_gamma_of_one_over_2_2_exactly() {
    let srgb = |depth: png::BitDepth, tag: &dyn Fn(&mut png::Encoder<&mut Vec<u8>>)| {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, 1, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(depth);
        tag(&mut encoder);
        let texel = vec![9; if depth == png::BitDepth::Sixteen { 6 } else { 3 }];
        encoder.write_header().unwrap().write_image_data(&texel).unwrap();
        shape_of(Kind::Png, &file).unwrap().srgb
    };
    let chunk = |encoder: &mut png::Encoder<&mut Vec<u8>>| encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let gamma = |scaled: u32| move |encoder: &mut png::Encoder<&mut Vec<u8>>| encoder.set_source_gamma(png::ScaledFloat::from_scaled(scaled));
    let eight = png::BitDepth::Eight;
    assert_eq!((srgb(eight, &chunk), srgb(png::BitDepth::Sixteen, &chunk), srgb(eight, &|_| ())), (true, false, false));
    assert_eq!([45455, 45454, 100_000].map(|scaled| srgb(eight, &gamma(scaled))), [true, false, false]);
}

#[test]
fn a_jpeg_decodes_to_the_texels_every_build_gave() {
    let image = image_of(Kind::Jpeg, include_bytes!("eight.jpg")).unwrap();
    assert_eq!((image.width, image.height), (8, 8));
    let first = [0, 18, 0, 255, 16, 19, 0, 255, 52, 24, 2, 255, 84, 28, 31, 255, 107, 23, 21, 255, 127, 25, 3, 255, 164, 48, 0, 255, 198, 74, 14, 255];
    assert_eq!(image.rgba[..32], first);
}
