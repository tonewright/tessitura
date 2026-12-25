// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// IEEE 754 half to single, as an R16_FLOAT element stores it.
///
/// The subnormal case is done in float arithmetic rather than by shifting an
/// exponent into place: that is where hand-rolled conversions go wrong, and
/// none of this is hot enough to earn the risk.
pub fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0f32 } else { 1.0 };
    let exponent = ((bits >> 10) & 0x1f) as i32;
    let fraction = (bits & 0x03ff) as u32;

    match exponent {
        0 => sign * fraction as f32 * 5.960_464_5e-8, // 2^-24
        0x1f if fraction == 0 => sign * f32::INFINITY,
        0x1f => f32::NAN,
        _ => f32::from_bits(
            ((bits as u32 & 0x8000) << 16) | (((exponent + 112) as u32) << 23) | (fraction << 13),
        ),
    }
}

/// Single to IEEE 754 half, rounded to nearest even, the inverse of [`half`].
pub fn to_half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let mantissa = bits & 0x7f_ffff;
    if exponent == 0xff {
        return sign | 0x7c00 | if mantissa != 0 { 0x200 } else { 0 };
    }
    let e = exponent - 127 + 15;
    if e >= 0x1f {
        return sign | 0x7c00;
    }
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        let m = mantissa | 0x80_0000;
        let shift = (14 - e) as u32;
        let rounded = (m >> shift) + (((m >> (shift - 1)) & 1) & (((m & ((1 << (shift - 1)) - 1)) != 0) as u32 | ((m >> shift) & 1)));
        return sign | rounded as u16;
    }
    let base = ((e as u32) << 10) | (mantissa >> 13);
    let rest = mantissa & 0x1fff;
    let up = rest > 0x1000 || (rest == 0x1000 && base & 1 == 1);
    sign | (base + up as u32) as u16
}

#[cfg(test)]
mod tests;
