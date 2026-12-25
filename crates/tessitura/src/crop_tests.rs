// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#[test]
fn a_crop_keeps_the_texels_of_its_rect_and_stops_at_the_image_s_edge() {
    let mut rgba = vec![0u8; 4 * 4 * 4];
    rgba[..4].copy_from_slice(&[9, 8, 7, 6]);
    let image = crate::Image { width: 4, height: 4, rgba };
    let crop = image.cropped(crate::Rect { x: 0, y: 0, width: 2, height: 1 });
    assert_eq!((crop.width, crop.height, crop.rgba), (2, 1, vec![9, 8, 7, 6, 0, 0, 0, 0]));
    let edge = image.cropped(crate::Rect { x: 3, y: 2, width: 5, height: 5 });
    assert_eq!((edge.width, edge.height), (1, 2));
}

#[test]
fn a_rect_s_rows_are_added_after_what_is_held_and_copied_from_another_image_alone() {
    let from = crate::Image { width: 3, height: 2, rgba: (0..24).collect() };
    let mut out = vec![99];
    from.rows_into(crate::Rect { x: 1, y: 1, width: 5, height: 5 }, &mut out);
    assert_eq!(out, [99, 16, 17, 18, 19, 20, 21, 22, 23]);
    let mut image = crate::Image { rgba: vec![0; 24], ..from.clone() };
    image.copy_rect(&from, crate::Rect { x: 1, y: 1, width: 1, height: 9 });
    assert_eq!(image.rgba[16..20], [16, 17, 18, 19]);
    assert_eq!(image.rgba.iter().filter(|&&byte| byte != 0).count(), 4);
}
