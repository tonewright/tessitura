// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A DXGI format's family: the typeless member it shares with its siblings, its sRGB and plain members, whether it is a
//! depth format, what one element of it takes and the value a half-float one holds. Facts about Microsoft's numbering,
//! so it depends on nothing, for the readers that compare formats without reading pixels, the decoders of a half, and
//! the names files and clients read a format by.

mod element;
mod half;
mod names;
pub mod format;
pub use element::Element;
pub use half::{half, to_half};
pub use names::{dxgi_named, format_name, format_number, format_tabled, NAMES};

/// How an engine makes its textures: as Unreal makes them, a format with an sRGB twin as its family's typeless member and
/// any other as it is stored, or each as it is stored, as Unity makes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Made {
    /// As its family's typeless member, where the family has an sRGB one.
    Typeless,
    /// In the format it is stored in.
    Stored,
}

impl Made {
    /// Every way.
    pub const ALL: [Made; 2] = [Made::Typeless, Made::Stored];

    /// The word a table spells it by.
    pub const fn word(self) -> &'static str {
        match self {
            Made::Typeless => "typeless",
            Made::Stored => "stored",
        }
    }

    /// The way [`Made::word`] spells `word`.
    pub fn named(word: &str) -> Option<Made> {
        Made::ALL.into_iter().find(|made| made.word() == word)
    }

    /// The format a texture stored in DXGI format `dxgi` is made in.
    pub fn format(self, dxgi: u32) -> u32 {
        match self {
            Made::Typeless if in_space(dxgi, ColourSpace::Srgb) != in_space(dxgi, ColourSpace::Linear) => typeless(dxgi),
            Made::Typeless | Made::Stored => dxgi,
        }
    }
}

/// The typeless member of DXGI format `dxgi`'s family, the format itself where it has none.
pub fn typeless(dxgi: u32) -> u32 {
    match dxgi {
        1..=4 => 1,
        5..=8 => 5,
        9..=14 => 9,
        15..=18 => 15,
        19..=22 => 19,
        23..=25 | 89 => 23,
        27..=32 => 27,
        33..=38 => 33,
        39..=43 => 39,
        44..=47 => 44,
        48..=52 => 48,
        53..=59 => 53,
        60..=64 => 60,
        70..=72 => 70,
        73..=75 => 73,
        76..=78 => 76,
        79..=81 => 79,
        82..=84 => 82,
        87 | 90 | 91 => 90,
        88 | 92 | 93 => 92,
        94..=96 => 94,
        97..=99 => 97,
        other => other,
    }
}

/// The member a view of DXGI format `dxgi` reads it as where it states no other: a typeless family's plain member, or
/// its float one for a family of 16- or 32-bit channels, and the format itself where it is typed.
pub fn typed(dxgi: u32) -> u32 {
    match dxgi {
        1 => 2,
        5 => 6,
        9 => 10,
        15 => 16,
        19 => 21,
        23 => 24,
        27 => 28,
        33 => 34,
        39 => 41,
        44 => 46,
        48 => 49,
        53 => 54,
        60 => 61,
        70 => 71,
        73 => 74,
        76 => 77,
        79 => 80,
        82 => 83,
        90 => 87,
        92 => 88,
        94 => 95,
        97 => 98,
        other => other,
    }
}

/// The colour space a texture is viewed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ColourSpace {
    /// Gamma-encoded, which a sampler makes linear as it reads.
    Srgb,
    /// As stored.
    Linear,
}

impl ColourSpace {
    /// sRGB where `srgb`, else linear.
    pub fn of(srgb: bool) -> ColourSpace {
        if srgb { ColourSpace::Srgb } else { ColourSpace::Linear }
    }

    /// The space a word names, either case, spaces round it left out; none for any other word.
    pub fn of_word(word: &str) -> Option<ColourSpace> {
        match word.trim() {
            word if word.eq_ignore_ascii_case("srgb") => Some(ColourSpace::Srgb),
            word if word.eq_ignore_ascii_case("linear") => Some(ColourSpace::Linear),
            _ => None,
        }
    }

    /// Its word: `srgb` or `linear`.
    pub fn word(self) -> &'static str {
        match self {
            ColourSpace::Srgb => "srgb",
            ColourSpace::Linear => "linear",
        }
    }
}

/// The member of DXGI format `dxgi`'s family a view of it in `space` takes: its sRGB member or its plain one, as
/// DirectXTK's `MakeSRGB` and `MakeLinear` give them, and the format itself where its family has no sRGB member.
pub fn in_space(dxgi: u32, space: ColourSpace) -> u32 {
    let (plain, gamma) = match dxgi {
        28 | 29 => (28, 29),
        71 | 72 => (71, 72),
        74 | 75 => (74, 75),
        77 | 78 => (77, 78),
        87 | 91 => (87, 91),
        88 | 93 => (88, 93),
        98 | 99 => (98, 99),
        other => return other,
    };
    match space {
        ColourSpace::Srgb => gamma,
        ColourSpace::Linear => plain,
    }
}

/// Whether DXGI format `dxgi` is the sRGB member of its family.
pub fn is_srgb(dxgi: u32) -> bool {
    in_space(dxgi, ColourSpace::Linear) != dxgi
}

/// Whether DXGI format `dxgi` is one of D3D12's depth formats, the formats a depth view is made in.
pub fn is_depth(dxgi: u32) -> bool {
    matches!(dxgi, 20 | 40 | 45 | 55)
}

/// Bytes one element of a buffer viewed as DXGI format `dxgi` takes, by its family ([`typeless`]); 0 for a format no
/// typed buffer view is made as, a block-compressed one among them.
pub fn element_bytes(dxgi: u32) -> u32 {
    match typeless(dxgi) {
        60 | 65 => 1,
        48 | 53 | 85 | 86 | 115 => 2,
        23 | 26 | 27 | 33 | 39 | 90 | 92 => 4,
        9 | 15 => 8,
        5 => 12,
        1 => 16,
        _ => 0,
    }
}

/// The columns a vertex input fed in DXGI format `dxgi` reads as signed floats, a float or signed-normalized format's;
/// 0 for any other, whose values a shader unpacks itself.
pub fn signed_columns(dxgi: u32) -> u32 {
    match dxgi {
        2 | 10 | 13 | 31 => 4,
        6 => 3,
        16 | 34 | 37 | 51 => 2,
        41 | 54 | 58 | 63 => 1,
        _ => 0,
    }
}

const FAMILIES: [(u32, &str); 6] = [(71, "bc1"), (74, "bc2"), (77, "bc3"), (98, "bc7"), (28, "rgba8"), (87, "bgra8")];

/// The word DXGI `format`'s family is written as; none for a format no picture is named in.
pub fn family_word(format: u32) -> Option<&'static str> {
    FAMILIES.iter().find(|(member, _)| typeless(*member) == typeless(format)).map(|(_, word)| *word)
}

/// The typeless DXGI format of the family `word` names, ASCII case ignored; none for a word no family is written as.
pub fn family_of_word(word: &str) -> Option<u32> {
    FAMILIES.iter().find(|(_, w)| w.eq_ignore_ascii_case(word)).map(|(member, _)| typeless(*member))
}

#[cfg(test)]
mod tests;
