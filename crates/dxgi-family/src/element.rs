// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// A DXGI format a typed buffer's elements may take: a named colour format whose every channel is whole bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(into = "u32", try_from = "u32"))]
pub struct Element(u32);

impl Element {
    /// The format `word` names, its `DXGI_FORMAT_` prefix optional and in any case; `None` where a typed
    /// buffer's elements cannot take it.
    pub fn parse(word: &str) -> Option<Element> {
        let word = word.trim();
        let prefixed = word.get(..12).is_some_and(|head| head.eq_ignore_ascii_case("DXGI_FORMAT_"));
        Element::of(super::format_number(&if prefixed { word.to_string() } else { format!("DXGI_FORMAT_{word}") })?)
    }

    /// The format numbered `dxgi`; `None` where a typed buffer's elements cannot take it.
    pub fn of(dxgi: u32) -> Option<Element> {
        let named = super::names::named(dxgi)?;
        (!packed(dxgi) && !named.starts_with('D')).then_some(Element(dxgi))
    }

    /// Its DXGI number.
    pub fn dxgi(self) -> u32 {
        self.0
    }

    /// Bytes one element takes.
    pub fn bytes(self) -> u32 {
        super::element_bytes(self.0)
    }

    /// Its name without `DXGI_FORMAT_`.
    pub fn word(self) -> &'static str {
        super::names::named(self.0).unwrap_or_default()
    }
}

#[cfg(feature = "serde")]
impl From<Element> for u32 {
    fn from(element: Element) -> u32 {
        element.0
    }
}

#[cfg(feature = "serde")]
impl TryFrom<u32> for Element {
    type Error = String;

    fn try_from(dxgi: u32) -> Result<Element, String> {
        Element::of(dxgi).ok_or_else(|| format!("no typed buffer's elements are of DXGI format {dxgi}"))
    }
}

fn packed(dxgi: u32) -> bool {
    matches!(super::typeless(dxgi), 23 | 26 | 85 | 86 | 115)
}
