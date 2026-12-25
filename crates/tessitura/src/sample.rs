// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which texels a read of a texture takes, as a GPU's sampler takes them: a texel's centre is half a texel in.

#[cfg(test)]
mod tests;

/// Where a read past a texture's edge lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Address {
    /// On the edge texel: a point on a picture.
    Clamp,
    /// On the texture repeated: a mesh's coordinates, as a wrapping sampler reads them.
    Wrap,
}

/// The texel of a side `to` texels long under the centre of texel `at` of a side `of` long, as a GPU's nearest read
/// takes it there.
pub fn under(at: u32, of: u32, to: u32) -> u32 {
    if of == to {
        return at.min(to.saturating_sub(1));
    }
    ((2 * at as u64 + 1) * to as u64 / (2 * of.max(1) as u64)).min((to as u64).saturating_sub(1)) as u32
}

/// The texel a nearest read takes at `at`, in texels along a side `side` long.
pub fn nearest(at: f32, side: u32, address: Address) -> u32 {
    addressed(at.floor(), side, address)
}

/// The two texels a linear read blends at `at`, in texels along a side `side` long, and the share of the second: none
/// at a coordinate that is not finite.
pub fn linear(at: f32, side: u32, address: Address) -> ([u32; 2], f32) {
    let at = match address {
        Address::Clamp => (at - 0.5).clamp(0.0, side.saturating_sub(1) as f32),
        Address::Wrap => at - 0.5,
    };
    let (low, share) = (at.floor(), at - at.floor());
    ([addressed(low, side, address), addressed(low + 1.0, side, address)], if share.is_finite() { share } else { 0.0 })
}

fn addressed(texel: f32, side: u32, address: Address) -> u32 {
    let (texel, side) = (texel as i64, i64::from(side.max(1)));
    (match address {
        Address::Clamp => texel.clamp(0, side - 1),
        Address::Wrap => texel.rem_euclid(side),
    }) as u32
}
