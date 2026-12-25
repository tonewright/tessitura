// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use dxgi_family::half;

#[cfg(target_arch = "x86_64")]
mod avx2;

/// A value as a byte, clamped to zero and one and rounded.
pub(crate) fn unit_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

static BYTES: std::sync::LazyLock<Box<[u8]>> = std::sync::LazyLock::new(|| (0..=u16::MAX).map(|bits| unit_byte(half(bits))).collect());

/// The byte a half float decodes to.
#[inline]
pub(crate) fn byte(half: u16) -> u8 {
    BYTES[usize::from(half)]
}

/// The bytes a texel of three small floats packed in four bytes decodes to.
#[inline]
pub(crate) fn unpacked(packed: u32) -> [u8; 4] {
    // An eleven- or ten-bit float is a half float's exponent and the top of its mantissa, with no sign.
    let small = |bits: u32, shift: u32| byte((bits << shift) as u16);
    [small(packed & 0x7ff, 4), small((packed >> 11) & 0x7ff, 4), small(packed >> 22, 5), 255]
}

/// Texels of four half floats each.
#[allow(unsafe_code)]
pub(crate) fn halves(from: &[[u8; 8]], to: &mut [[u8; 4]]) {
    #[cfg(target_arch = "x86_64")]
    if crate::avx2::had() {
        // SAFETY: the processor has AVX2 and F16C, which are all the call asks for.
        return unsafe { avx2::halves(from, to) };
    }
    to.iter_mut().zip(from).for_each(|(to, from)| *to = crate::Format::Rgba16f.texel(from));
}

/// Texels of three small floats packed in four bytes each.
#[allow(unsafe_code)]
pub(crate) fn packed(from: &[[u8; 4]], to: &mut [[u8; 4]]) {
    #[cfg(target_arch = "x86_64")]
    if crate::avx2::had() {
        // SAFETY: the processor has AVX2 and F16C, which are all the call asks for.
        return unsafe { avx2::packed(from, to) };
    }
    to.iter_mut().zip(from).for_each(|(to, from)| *to = unpacked(u32::from_le_bytes(*from)));
}

#[cfg(test)]
mod tests;
