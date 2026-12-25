// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_half_decodes_the_values_a_uv_actually_holds() {
    assert_eq!(half(0x0000), 0.0);
    assert_eq!(half(0x3c00), 1.0);
    assert_eq!(half(0xbc00), -1.0);
    assert_eq!(half(0x4000), 2.0);
    assert_eq!(half(0x3800), 0.5);
    assert!((half(0x3555) - 0.333_251_95).abs() < 1e-7);
}

#[test]
fn a_half_subnormal_is_not_flushed_to_zero() {
    assert!((half(0x0001) - 5.960_464_5e-8).abs() < 1e-14);
    assert_eq!(half(0x8001), -half(0x0001));
}

#[test]
fn a_half_infinity_and_nan_survive_as_themselves() {
    assert!(half(0x7c00).is_infinite() && half(0x7c00) > 0.0);
    assert!(half(0xfc00).is_infinite() && half(0xfc00) < 0.0);
    assert!(half(0x7e00).is_nan());
}

#[test]
fn every_half_float_comes_back_to_its_own_bits() {
    for bits in 0..=u16::MAX {
        if bits & 0x7c00 == 0x7c00 && bits & 0x3ff != 0 {
            continue;
        }
        assert_eq!(to_half(half(bits)), bits, "{bits:#06x}");
    }
}
