// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sRGB transfer: a stored byte read in linear light and a value in linear light stored again.

use std::sync::OnceLock;

/// The stored value at and below which the sRGB transfer is a line.
pub const STORED_KNEE: f64 = 0.04045;
/// The linear value at and below which the sRGB transfer is a line.
pub const LINEAR_KNEE: f64 = 0.003_130_8;
/// The line's slope: a stored value is its linear one times this.
pub const SLOPE: f64 = 12.92;
/// The curve's scale: above the knee, linear is `((stored + OFFSET) / SCALE) ^ EXPONENT`.
pub const SCALE: f64 = 1.055;
/// The curve's offset, beside [`SCALE`].
pub const OFFSET: f64 = 0.055;
/// The curve's exponent, beside [`SCALE`].
pub const EXPONENT: f64 = 2.4;

/// A gamma-encoded value from 0 to 1 in linear light, by the sRGB transfer.
pub fn linear(v: f32) -> f32 {
    if v <= STORED_KNEE as f32 { v / SLOPE as f32 } else { ((v + OFFSET as f32) / SCALE as f32).powf(EXPONENT as f32) }
}

/// A stored byte as a value from 0 to 1, in linear light where `linear`.
pub fn decode(stored: u8, linear: bool) -> f32 {
    decoded(linear)[stored as usize]
}

/// What [`decode`] reads each stored byte as, in linear light where `linear`: one table for a loop over many bytes.
pub fn decoded(linear: bool) -> &'static [f32; 256] {
    if linear { to_linear() } else { as_stored() }
}

/// A value from 0 to 1 as the byte that stores it, gamma-encoded where `linear`; [`decode`]'s inverse on every byte.
pub fn encode(value: f32, linear: bool) -> u8 {
    let v = if value.is_nan() { 0.0 } else { value.clamp(0.0, 1.0) };
    if !linear {
        return (v * 255.0 + 0.5) as u8;
    }
    Encoder::new().byte(v)
}

/// [`encode`] of linear light, its tables found once for a loop over many values.
#[derive(Clone, Copy)]
pub(crate) struct Encoder {
    buckets: &'static [u8; BUCKETS],
    bounds: &'static [f32; 255],
}

impl Encoder {
    pub(crate) fn new() -> Self {
        Self { buckets: buckets(), bounds: bounds() }
    }

    /// The byte `value`, from 0 to 1, is stored as.
    #[inline(always)]
    pub(crate) fn byte(&self, value: f32) -> u8 {
        let at = self.buckets[((value * BUCKETS as f32) as usize).min(BUCKETS - 1)];
        at + u8::from(self.bounds.get(usize::from(at)).is_some_and(|&bound| bound <= value))
    }
}

/// The values in linear light at which [`encode`] steps to the next byte: byte `k + 1` from `steps()[k]` up.
pub fn steps() -> &'static [f32; 255] {
    bounds()
}

/// How many equal buckets [`encode`] splits 0 to 1 into: narrower than the closest two [`steps`], so a bucket holds at
/// most one and a value is one compare from its byte.
pub const BUCKETS: usize = 1 << 14;

/// The byte a value in linear light stores at each bucket's start, which [`encode`] reads first.
pub fn buckets() -> &'static [u8; BUCKETS] {
    static TABLE: OnceLock<[u8; BUCKETS]> = OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|i| bounds().iter().filter(|&&b| b <= i as f32 / BUCKETS as f32).count() as u8))
}

fn as_stored() -> &'static [f32; 256] {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|i| i as f32 / 255.0))
}

fn to_linear() -> &'static [f32; 256] {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|i| linear_of(i as f64 / 255.0) as f32))
}

fn bounds() -> &'static [f32; 255] {
    static TABLE: OnceLock<[f32; 255]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|k| {
            let byte = |v: f32| (gamma_of(v as f64) * 255.0 + 0.5) as usize;
            let mut bound = linear_of((k as f64 + 0.5) / 255.0) as f32;
            while byte(bound) <= k {
                bound = f32::from_bits(bound.to_bits() + 1);
            }
            while byte(f32::from_bits(bound.to_bits() - 1)) > k {
                bound = f32::from_bits(bound.to_bits() - 1);
            }
            bound
        })
    })
}

fn linear_of(v: f64) -> f64 {
    if v <= STORED_KNEE { v / SLOPE } else { ((v + OFFSET) / SCALE).powf(EXPONENT) }
}

fn gamma_of(v: f64) -> f64 {
    if v <= LINEAR_KNEE { v * SLOPE } else { SCALE * v.powf(1.0 / EXPONENT) - OFFSET }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_reads_back_as_itself() {
        for linear in [false, true] {
            assert!((0..=255u8).all(|b| encode(decode(b, linear), linear) == b));
        }
        assert_eq!(encode(f32::NAN, true), 0);
        for (k, &step) in steps().iter().enumerate() {
            assert_eq!((encode(step, true), encode(f32::from_bits(step.to_bits() - 1), true)), (k as u8 + 1, k as u8));
        }
        let gamma = |v: f64| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        assert!((0..=1 << 20).map(|i| i as f32 / (1 << 20) as f32).all(|v| encode(v, true) == (gamma(v as f64) * 255.0 + 0.5) as u8));
    }
}
