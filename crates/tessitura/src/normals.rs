// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A tangent-space normal as a texture stores it.

/// A tangent-space normal stored in two channels from 0 to 1, its third made so it is one long.
pub fn unpacked(red: f32, green: f32) -> [f32; 3] {
    let (x, y) = (red * 2.0 - 1.0, green * 2.0 - 1.0);
    [x, y, (1.0 - x * x - y * y).max(0.0).sqrt()]
}
