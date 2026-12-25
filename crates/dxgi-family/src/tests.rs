// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#[test]
fn an_element_is_its_familys_bytes_and_a_block_family_none() {
    assert_eq!([61, 49, 54, 55, 42, 40, 28, 87, 10, 16, 6, 2, 71, 45].map(super::element_bytes), [1, 2, 2, 2, 4, 4, 4, 4, 8, 8, 12, 16, 0, 0]);
    assert_eq!([24, 25, 26, 88, 65, 85, 86, 115, 67].map(super::element_bytes), [4, 4, 4, 4, 1, 2, 2, 2, 0]);
}

#[test]
fn a_format_s_typeless_twin_is_its_family_s_and_one_with_no_family_is_its_own() {
    assert_eq!([61, 60, 62, 64].map(super::typeless), [60; 4]);
    assert_eq!([84, 99, 91, 93, 96].map(super::typeless), [82, 97, 90, 92, 94]);
    assert_eq!([89, 65].map(super::typeless), [23, 65]);
}

#[test]
fn a_texture_is_made_typeless_where_its_format_has_an_srgb_twin_and_as_stored_otherwise() {
    assert_eq!([28, 99].map(|dxgi| super::Made::Typeless.format(dxgi)), [27, 97]);
    assert_eq!([30, 61, 83].map(|dxgi| super::Made::Typeless.format(dxgi)), [30, 61, 83]);
    assert_eq!([99, 61].map(|dxgi| super::Made::Stored.format(dxgi)), [99, 61]);
}

#[test]
fn a_typeless_format_is_viewed_as_its_familys_plain_or_float_member_and_a_typed_one_as_itself() {
    let typeless = [1, 5, 9, 15, 19, 23, 27, 33, 39, 44, 48, 53, 60, 70, 73, 76, 79, 82, 90, 92, 94, 97];
    let read_as = [2, 6, 10, 16, 21, 24, 28, 34, 41, 46, 49, 54, 61, 71, 74, 77, 80, 83, 87, 88, 95, 98];
    assert_eq!(typeless.map(super::typed), read_as);
    assert_eq!([28, 29, 55, 45, 0].map(super::typed), [28, 29, 55, 45, 0]);
    for dxgi in 0..=132 {
        assert_eq!(super::typeless(super::typed(dxgi)), super::typeless(dxgi));
    }
}

#[test]
fn a_format_is_named_where_known_and_numbered_where_not() {
    assert_eq!(super::format_name(42), "DXGI_FORMAT_R32_UINT");
    assert_eq!(super::format_number("DXGI_FORMAT_R32_UINT"), Some(42));
    assert_eq!(super::format_name(99), "DXGI_FORMAT_99");
    assert_eq!(super::format_number("DXGI_FORMAT_99"), Some(99));
    assert_eq!(super::format_number("R32_UINT"), None);
    assert_eq!(["BC7_UNORM_SRGB", "R32_UINT", "DXGI_FORMAT_R32_UINT", "r32_uint", "99"].map(super::format_tabled), [Some(99), Some(42), None, None, None]);
}

#[test]
fn a_view_in_a_colour_space_takes_its_family_s_member_of_it_and_a_family_with_none_itself() {
    let plain = [28, 71, 74, 77, 87, 88, 98];
    let gamma = [29, 72, 75, 78, 91, 93, 99];
    assert_eq!(plain.map(|dxgi| crate::in_space(dxgi, crate::ColourSpace::Srgb)), gamma);
    assert_eq!(gamma.map(|dxgi| crate::in_space(dxgi, crate::ColourSpace::Linear)), plain);
    assert_eq!(plain.map(|dxgi| crate::in_space(dxgi, crate::ColourSpace::Linear)), plain);
    assert_eq!(gamma.map(|dxgi| crate::in_space(dxgi, crate::ColourSpace::Srgb)), gamma);
    assert_eq!([27, 61, 80, 83, 92, 95, 10].map(|dxgi| crate::in_space(dxgi, crate::ColourSpace::Srgb)), [27, 61, 80, 83, 92, 95, 10]);
}

#[test]
fn the_srgb_members_are_the_srgb_ones() {
    assert_eq!([72, 75, 78, 99, 29, 91, 93].map(super::is_srgb), [true; 7]);
    assert_eq!([71, 74, 77, 98, 83, 80, 27, 28, 87, 88, 90, 92].map(super::is_srgb), [false; 12]);
}

#[test]
fn a_depth_format_is_one_a_depth_view_is_made_in_and_its_typeless_family_none() {
    assert_eq!([20, 40, 45, 55].map(super::is_depth), [true; 4]);
    assert_eq!([0, 19, 21, 39, 41, 44, 46, 53, 54, 56, 61].map(super::is_depth), [false; 11]);
}

#[test]
fn a_colour_space_is_named_by_its_word_in_either_case_written_lower_and_told_by_a_flag() {
    assert_eq!(["sRGB", " Linear ", "gamma"].map(crate::ColourSpace::of_word), [Some(crate::ColourSpace::Srgb), Some(crate::ColourSpace::Linear), None]);
    assert_eq!([true, false].map(crate::ColourSpace::of), [crate::ColourSpace::Srgb, crate::ColourSpace::Linear]);
    assert_eq!([crate::ColourSpace::Srgb, crate::ColourSpace::Linear].map(crate::ColourSpace::word), ["srgb", "linear"]);
}

#[test]
fn an_element_is_a_named_colour_format_a_buffer_reads_by_its_word_with_or_without_its_prefix() {
    let read = |word: &str| super::Element::parse(word).map(|e| (e.dxgi(), e.bytes(), e.word()));
    assert_eq!(read(" r32g32b32a32_float "), Some((2, 16, "R32G32B32A32_FLOAT")));
    assert_eq!(read("DXGI_FORMAT_R16G16B16A16_FLOAT"), Some((10, 8, "R16G16B16A16_FLOAT")));
    assert_eq!(["D32_FLOAT", "DXGI_FORMAT_999", "BC1_UNORM", "R11G11B10_FLOAT", "R10G10B10A2_UINT", "nothing"].map(super::Element::parse), [None; 6]);
}

#[test]
fn a_vertex_input_reads_signed_floats_only_from_a_float_or_signed_normalized_format() {
    assert_eq!([2, 6, 31, 13, 37, 54, 63].map(super::signed_columns), [4, 3, 4, 4, 2, 1, 1]);
    assert_eq!([28, 30, 24, 26, 1, 0, 87].map(super::signed_columns), [0; 7]);
}

#[test]
fn a_family_is_written_as_one_word_for_every_view_of_it_and_read_back_as_its_typeless_format() {
    assert_eq!((crate::family_word(98), crate::family_word(99), crate::family_word(97)), (Some("bc7"), Some("bc7"), Some("bc7")));
    assert_eq!(crate::family_of_word("BC7"), Some(crate::typeless(98)));
    assert_eq!(crate::family_word(91).and_then(crate::family_of_word), Some(crate::typeless(87)));
    assert!(crate::family_word(80).is_none() && crate::family_of_word("bc4").is_none());
}

#[cfg(feature = "serde")]
#[test]
fn an_element_is_read_back_from_a_number_a_typed_buffer_takes_and_refused_from_any_other() {
    use super::Element;
    use serde::de::{value::Error, Deserialize, IntoDeserializer};
    let read = |dxgi: u32| Element::deserialize(IntoDeserializer::<Error>::into_deserializer(dxgi)).ok();
    assert_eq!([2, 45, 71, 900].map(read), [Element::parse("R32G32B32A32_FLOAT"), None, None, None]);
}
