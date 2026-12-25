// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Faces, Header};

/// Where each level of a surface starts in the file it is read from, and how wide a row of it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Levels {
    /// The byte each level starts at.
    pub offsets: Vec<u64>,
    /// The bytes a row of each level's storage takes: a row of blocks, or of texels.
    pub pitches: Vec<u32>,
}

impl Header {
    fn alone(&self) -> bool {
        self.faces == Faces::One && self.depth == 1 && self.layers == 1
    }

    /// Where each level of each face starts in a file of `length` bytes, face by face, and how wide a row of it is, of an
    /// array its first layer's; none where the file ends before one.
    pub fn levels(&self, length: usize) -> Option<Levels> {
        let mut out = Levels::default();
        for face in 0..self.faces.count() {
            for mip in 0..self.mips {
                let range = self.face_range_of(face, mip).ok()?;
                if range.end > length {
                    return None;
                }
                out.offsets.push(range.start as u64);
                out.pitches.push(self.format.row_of(self.size_of(mip).0).1 as u32);
            }
        }
        Some(out)
    }

    /// Its top in a file of `length` bytes, then every level of `chain`, a file of `chain_length` bytes built from it
    /// with each level below its top down to 1×1; none where `chain` is not that.
    pub fn chained(&self, length: usize, chain: &Header, chain_length: usize) -> Option<Levels> {
        let fits = self.alone() && chain.alone() && self.mips < self.full_chain() && chain.mips + 1 == self.full_chain() && chain.dxgi == self.dxgi;
        if !fits || (chain.width, chain.height) != self.size_of(1) {
            return None;
        }
        let mut top = *self;
        top.mips = 1;
        let (mut out, below) = (top.levels(length)?, chain.levels(chain_length)?);
        out.offsets.extend(below.offsets);
        out.pitches.extend(below.pitches);
        Some(out)
    }

    /// Its own levels in a file of `length` bytes, nothing for those down to `first`, then every level of `small`, a
    /// file of `small_length` bytes built from it with each level from `first` down to 1×1; none where `small` is not that.
    pub fn over_small(&self, length: usize, small: &Header, small_length: usize, first: u32) -> Option<Levels> {
        let fits = self.alone() && small.alone() && self.mips <= first && small.mips + first == self.full_chain() && small.dxgi == self.dxgi;
        if !fits || (small.width, small.height) != self.size_of(first) {
            return None;
        }
        let (mut out, below) = (self.levels(length)?, small.levels(small_length)?);
        out.offsets.resize(first as usize, 0);
        out.pitches.resize(first as usize, 0);
        out.offsets.extend(below.offsets);
        out.pitches.extend(below.pitches);
        Some(out)
    }
}
