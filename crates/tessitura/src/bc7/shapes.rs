// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the numbers a BC7 block holds stand for, as the format's specification lists them.

/// The half each of a block's sixteen texels is of, by the shape number of a block in two subsets.
pub static HALVES: [[u8; 16]; 64] = spread(&TWO, 1);
/// The third each texel is of, by the shape number of a block in three subsets.
pub static THIRDS: [[u8; 16]; 64] = spread(&THREE, 2);

/// The texel besides the first whose index a block in two subsets stores a bit short, by its shape number.
pub const SHORT_OF_HALVES: [u8; 64] = [
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,
    15, 2, 8, 2, 2, 8, 8, 15, 2, 8, 2, 2, 8, 8, 2, 2,
    15, 15, 6, 8, 2, 8, 15, 15, 2, 8, 2, 2, 2, 15, 15, 6,
    6, 2, 6, 8, 15, 15, 2, 2, 15, 15, 15, 15, 15, 2, 2, 15,
];
/// The two texels besides the first whose indices a block in three subsets stores a bit short, by its shape number.
pub const SHORT_OF_THIRDS: [[u8; 2]; 64] = [
    [3, 15], [3, 8], [8, 15], [3, 15], [8, 15], [3, 15], [3, 15], [8, 15],
    [8, 15], [8, 15], [6, 15], [6, 15], [6, 15], [5, 15], [3, 15], [3, 8],
    [3, 15], [3, 8], [8, 15], [3, 15], [3, 15], [3, 8], [6, 15], [8, 10],
    [3, 5], [8, 15], [6, 8], [6, 10], [8, 15], [5, 15], [10, 15], [8, 15],
    [8, 15], [3, 15], [3, 15], [5, 10], [6, 10], [8, 10], [8, 9], [10, 15],
    [6, 15], [3, 15], [8, 15], [5, 15], [3, 15], [6, 15], [6, 15], [8, 15],
    [3, 15], [3, 15], [5, 15], [5, 15], [5, 15], [8, 15], [5, 15], [10, 15],
    [5, 15], [10, 15], [8, 15], [13, 15], [3, 15], [12, 15], [3, 15], [3, 8],
];

/// How far from its first end to its second each index of two bits stands, in sixty-fourths.
pub const TWO_BITS: [u8; 4] = [0, 21, 43, 64];
/// How far each index of three bits stands.
pub const THREE_BITS: [u8; 8] = [0, 9, 18, 27, 37, 46, 55, 64];
/// How far each index of four bits stands.
pub const FOUR_BITS: [u8; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

const TWO: [u32; 64] = [
    0xcccc, 0x8888, 0xeeee, 0xecc8, 0xc880, 0xfeec, 0xfec8, 0xec80,
    0xc800, 0xffec, 0xfe80, 0xe800, 0xffe8, 0xff00, 0xfff0, 0xf000,
    0xf710, 0x008e, 0x7100, 0x08ce, 0x008c, 0x7310, 0x3100, 0x8cce,
    0x088c, 0x3110, 0x6666, 0x366c, 0x17e8, 0x0ff0, 0x718e, 0x399c,
    0xaaaa, 0xf0f0, 0x5a5a, 0x33cc, 0x3c3c, 0x55aa, 0x9696, 0xa55a,
    0x73ce, 0x13c8, 0x324c, 0x3bdc, 0x6996, 0xc33c, 0x9966, 0x0660,
    0x0272, 0x04e4, 0x4e40, 0x2720, 0xc936, 0x936c, 0x39c6, 0x639c,
    0x9336, 0x9cc6, 0x817e, 0xe718, 0xccf0, 0x0fcc, 0x7744, 0xee22,
];
const THREE: [u32; 64] = [
    0xaa685050, 0x6a5a5040, 0x5a5a4200, 0x5450a0a8, 0xa5a50000, 0xa0a05050, 0x5555a0a0, 0x5a5a5050,
    0xaa550000, 0xaa555500, 0xaaaa5500, 0x90909090, 0x94949494, 0xa4a4a4a4, 0xa9a59450, 0x2a0a4250,
    0xa5945040, 0x0a425054, 0xa5a5a500, 0x55a0a0a0, 0xa8a85454, 0x6a6a4040, 0xa4a45000, 0x1a1a0500,
    0x0050a4a4, 0xaaa59090, 0x14696914, 0x69691400, 0xa08585a0, 0xaa821414, 0x50a4a450, 0x6a5a0200,
    0xa9a58000, 0x5090a0a8, 0xa8a09050, 0x24242424, 0x00aa5500, 0x24924924, 0x24499224, 0x50a50a50,
    0x500aa550, 0xaaaa4444, 0x66660000, 0xa5a0a5a0, 0x50a050a0, 0x69286928, 0x44aaaa44, 0x66666600,
    0xaa444444, 0x54a854a8, 0x95809580, 0x96969600, 0xa85454a8, 0x80959580, 0xaa141414, 0x96960000,
    0xaaaa1414, 0xa05050a0, 0xa0a5a5a0, 0x96000000, 0x40804080, 0xa9a8a9a8, 0xaaaaaa44, 0x2a4a5254,
];

const fn spread(packed: &[u32; 64], bits: usize) -> [[u8; 16]; 64] {
    let mut out = [[0; 16]; 64];
    let mut at = 0;
    while at < 64 * 16 {
        out[at / 16][at % 16] = (packed[at / 16] >> (at % 16 * bits) & ((1 << bits) - 1)) as u8;
        at += 1;
    }
    out
}
