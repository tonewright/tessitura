// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a BC6H block keeps the bits of its ends, as the format's specification lists them. Taken from
//! `bcdec_rs`; see NOTICES.md.

/// How a block of one mode is laid out.
pub(super) struct Mode {
    /// How many of a block's lowest bits say its mode.
    pub(super) code_bits: u32,
    /// Whether its ends are of two subsets, each index then of three bits; one subset's are of four.
    pub(super) halves: bool,
    /// Whether every end but the first is stored as its distance from the first.
    pub(super) apart: bool,
    /// How wide the first end is.
    pub(super) first: u32,
    /// How wide each other end's red, green and blue are.
    pub(super) others: [u32; 3],
    /// The bits after the code, lowest first: which end's channel they are of, the lowest of it they hold, and how many.
    pub(super) fields: &'static [(usize, u32, u32)],
}

const RW: usize = 0;
const RX: usize = 1;
const RY: usize = 2;
const RZ: usize = 3;
const GW: usize = 4;
const GX: usize = 5;
const GY: usize = 6;
const GZ: usize = 7;
const BW: usize = 8;
const BX: usize = 9;
const BY: usize = 10;
const BZ: usize = 11;

pub(super) const MODES: [Mode; 14] = [
    // 0b00
    Mode {
        code_bits: 2,
        halves: true,
        apart: true,
        first: 10,
        others: [5, 5, 5],
        fields: &[
            (GY, 4, 1), (BY, 4, 1), (BZ, 4, 1), (RW, 0, 10), (GW, 0, 10), (BW, 0, 10), (RX, 0, 5), (GZ, 4, 1),
            (GY, 0, 4), (GX, 0, 5), (BZ, 0, 1), (GZ, 0, 4), (BX, 0, 5), (BZ, 1, 1), (BY, 0, 4), (RY, 0, 5), (BZ, 2, 1),
            (RZ, 0, 5), (BZ, 3, 1),
        ],
    },
    // 0b01
    Mode {
        code_bits: 2,
        halves: true,
        apart: true,
        first: 7,
        others: [6, 6, 6],
        fields: &[
            (GY, 5, 1), (GZ, 4, 1), (GZ, 5, 1), (RW, 0, 7), (BZ, 0, 1), (BZ, 1, 1), (BY, 4, 1), (GW, 0, 7), (BY, 5, 1),
            (BZ, 2, 1), (GY, 4, 1), (BW, 0, 7), (BZ, 3, 1), (BZ, 5, 1), (BZ, 4, 1), (RX, 0, 6), (GY, 0, 4), (GX, 0, 6),
            (GZ, 0, 4), (BX, 0, 6), (BY, 0, 4), (RY, 0, 6), (RZ, 0, 6),
        ],
    },
    // 0b00010
    Mode {
        code_bits: 5,
        halves: true,
        apart: true,
        first: 11,
        others: [5, 4, 4],
        fields: &[
            (RW, 0, 10), (GW, 0, 10), (BW, 0, 10), (RX, 0, 5), (RW, 10, 1), (GY, 0, 4), (GX, 0, 4), (GW, 10, 1),
            (BZ, 0, 1), (GZ, 0, 4), (BX, 0, 4), (BW, 10, 1), (BZ, 1, 1), (BY, 0, 4), (RY, 0, 5), (BZ, 2, 1), (RZ, 0, 5),
            (BZ, 3, 1),
        ],
    },
    // 0b00110
    Mode {
        code_bits: 5,
        halves: true,
        apart: true,
        first: 11,
        others: [4, 5, 4],
        fields: &[
            (RW, 0, 10), (GW, 0, 10), (BW, 0, 10), (RX, 0, 4), (RW, 10, 1), (GZ, 4, 1), (GY, 0, 4), (GX, 0, 5),
            (GW, 10, 1), (GZ, 0, 4), (BX, 0, 4), (BW, 10, 1), (BZ, 1, 1), (BY, 0, 4), (RY, 0, 4), (BZ, 0, 1),
            (BZ, 2, 1), (RZ, 0, 4), (GY, 4, 1), (BZ, 3, 1),
        ],
    },
    // 0b01010
    Mode {
        code_bits: 5,
        halves: true,
        apart: true,
        first: 11,
        others: [4, 4, 5],
        fields: &[
            (RW, 0, 10), (GW, 0, 10), (BW, 0, 10), (RX, 0, 4), (RW, 10, 1), (BY, 4, 1), (GY, 0, 4), (GX, 0, 4),
            (GW, 10, 1), (BZ, 0, 1), (GZ, 0, 4), (BX, 0, 5), (BW, 10, 1), (BY, 0, 4), (RY, 0, 4), (BZ, 1, 1),
            (BZ, 2, 1), (RZ, 0, 4), (BZ, 4, 1), (BZ, 3, 1),
        ],
    },
    // 0b01110
    Mode {
        code_bits: 5,
        halves: true,
        apart: true,
        first: 9,
        others: [5, 5, 5],
        fields: &[
            (RW, 0, 9), (BY, 4, 1), (GW, 0, 9), (GY, 4, 1), (BW, 0, 9), (BZ, 4, 1), (RX, 0, 5), (GZ, 4, 1), (GY, 0, 4),
            (GX, 0, 5), (BZ, 0, 1), (GZ, 0, 4), (BX, 0, 5), (BZ, 1, 1), (BY, 0, 4), (RY, 0, 5), (BZ, 2, 1), (RZ, 0, 5),
            (BZ, 3, 1),
        ],
    },
    // 0b10010
    Mode {
        code_bits: 5,
        halves: true,
        apart: true,
        first: 8,
        others: [6, 5, 5],
        fields: &[
            (RW, 0, 8), (GZ, 4, 1), (BY, 4, 1), (GW, 0, 8), (BZ, 2, 1), (GY, 4, 1), (BW, 0, 8), (BZ, 3, 1), (BZ, 4, 1),
            (RX, 0, 6), (GY, 0, 4), (GX, 0, 5), (BZ, 0, 1), (GZ, 0, 4), (BX, 0, 5), (BZ, 1, 1), (BY, 0, 4), (RY, 0, 6),
            (RZ, 0, 6),
        ],
    },
    // 0b10110
    Mode {
        code_bits: 5,
        halves: true,
        apart: true,
        first: 8,
        others: [5, 6, 5],
        fields: &[
            (RW, 0, 8), (BZ, 0, 1), (BY, 4, 1), (GW, 0, 8), (GY, 5, 1), (GY, 4, 1), (BW, 0, 8), (GZ, 5, 1), (BZ, 4, 1),
            (RX, 0, 5), (GZ, 4, 1), (GY, 0, 4), (GX, 0, 6), (GZ, 0, 4), (BX, 0, 5), (BZ, 1, 1), (BY, 0, 4), (RY, 0, 5),
            (BZ, 2, 1), (RZ, 0, 5), (BZ, 3, 1),
        ],
    },
    // 0b11010
    Mode {
        code_bits: 5,
        halves: true,
        apart: true,
        first: 8,
        others: [5, 5, 6],
        fields: &[
            (RW, 0, 8), (BZ, 1, 1), (BY, 4, 1), (GW, 0, 8), (BY, 5, 1), (GY, 4, 1), (BW, 0, 8), (BZ, 5, 1), (BZ, 4, 1),
            (RX, 0, 5), (GZ, 4, 1), (GY, 0, 4), (GX, 0, 5), (BZ, 0, 1), (GZ, 0, 4), (BX, 0, 6), (BY, 0, 4), (RY, 0, 5),
            (BZ, 2, 1), (RZ, 0, 5), (BZ, 3, 1),
        ],
    },
    // 0b11110
    Mode {
        code_bits: 5,
        halves: true,
        apart: false,
        first: 6,
        others: [6, 6, 6],
        fields: &[
            (RW, 0, 6), (GZ, 4, 1), (BZ, 0, 1), (BZ, 1, 1), (BY, 4, 1), (GW, 0, 6), (GY, 5, 1), (BY, 5, 1), (BZ, 2, 1),
            (GY, 4, 1), (BW, 0, 6), (GZ, 5, 1), (BZ, 3, 1), (BZ, 5, 1), (BZ, 4, 1), (RX, 0, 6), (GY, 0, 4), (GX, 0, 6),
            (GZ, 0, 4), (BX, 0, 6), (BY, 0, 4), (RY, 0, 6), (RZ, 0, 6),
        ],
    },
    // 0b00011
    Mode {
        code_bits: 5,
        halves: false,
        apart: false,
        first: 10,
        others: [10, 10, 10],
        fields: &[
            (RW, 0, 10), (GW, 0, 10), (BW, 0, 10), (RX, 0, 10), (GX, 0, 10), (BX, 0, 10),
        ],
    },
    // 0b00111
    Mode {
        code_bits: 5,
        halves: false,
        apart: true,
        first: 11,
        others: [9, 9, 9],
        fields: &[
            (RW, 0, 10), (GW, 0, 10), (BW, 0, 10), (RX, 0, 9), (RW, 10, 1), (GX, 0, 9), (GW, 10, 1), (BX, 0, 9),
            (BW, 10, 1),
        ],
    },
    // 0b01011
    Mode {
        code_bits: 5,
        halves: false,
        apart: true,
        first: 12,
        others: [8, 8, 8],
        fields: &[
            (RW, 0, 10), (GW, 0, 10), (BW, 0, 10), (RX, 0, 8), (RW, 11, 1), (RW, 10, 1), (GX, 0, 8), (GW, 11, 1),
            (GW, 10, 1), (BX, 0, 8), (BW, 11, 1), (BW, 10, 1),
        ],
    },
    // 0b01111
    Mode {
        code_bits: 5,
        halves: false,
        apart: true,
        first: 16,
        others: [4, 4, 4],
        fields: &[
            (RW, 0, 10), (GW, 0, 10), (BW, 0, 10), (RX, 0, 4), (RW, 15, 1), (RW, 14, 1), (RW, 13, 1), (RW, 12, 1),
            (RW, 11, 1), (RW, 10, 1), (GX, 0, 4), (GW, 15, 1), (GW, 14, 1), (GW, 13, 1), (GW, 12, 1), (GW, 11, 1),
            (GW, 10, 1), (BX, 0, 4), (BW, 15, 1), (BW, 14, 1), (BW, 13, 1), (BW, 12, 1), (BW, 11, 1), (BW, 10, 1),
        ],
    },
];
