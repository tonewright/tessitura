// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_texel_reads_the_texel_under_its_centre_at_any_size() {
    assert_eq!([0, 1].map(|x| under(x, 2, 4)), [1, 3]);
    assert_eq!([0, 1, 2, 3].map(|x| under(x, 4, 2)), [0, 0, 1, 1]);
    assert_eq!([0, 1, 2].map(|x| under(x, 3, 3)), [0, 1, 2]);
}

#[test]
fn a_read_past_the_edge_holds_the_edge_texel_clamped_and_the_far_one_wrapped() {
    assert_eq!([nearest(4.0, 4, Address::Clamp), nearest(4.0, 4, Address::Wrap)], [3, 0]);
    assert_eq!([nearest(-0.5, 4, Address::Clamp), nearest(-0.5, 4, Address::Wrap)], [0, 3]);
    assert_eq!(linear(0.25, 4, Address::Clamp), ([0, 1], 0.0));
    assert_eq!(linear(0.25, 4, Address::Wrap), ([3, 0], 0.75));
}

#[test]
fn a_linear_read_takes_a_texel_whole_at_its_centre_and_blends_its_neighbour_towards_the_next() {
    assert_eq!(linear(1.5, 4, Address::Clamp), ([1, 2], 0.0));
    assert_eq!(linear(2.25, 4, Address::Clamp), ([1, 2], 0.75));
    assert_eq!([f32::NAN, f32::INFINITY].map(|at| linear(at, 4, Address::Wrap).1), [0.0, 0.0]);
}
