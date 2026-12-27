// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use rustc_hash::FxHashMap;

use crate::Target;

// A block's texels, and the bytes it stands in for where a channel is held exact.
pub(crate) type Key = ([u8; 64], [u8; 16]);

#[derive(Debug, Clone, Copy)]
pub(crate) struct Coded {
    pub bytes: [u8; 16],
    pub inexact: bool,
}

/// Remembers encoded BC7 blocks between calls of [`encode_levels`](crate::encode_levels). A block met again gives the same
/// bytes as encoding it would, in less time. It only grows, by 100 to 200 bytes for each different block. Other
/// formats encode faster than a block is looked up, and do not use it.
#[derive(Default)]
pub struct Memo {
    targets: Vec<(Target, FxHashMap<Key, Coded>)>,
}

impl Memo {
    pub(crate) fn get(&self, target: Target, key: &Key) -> Option<Coded> {
        self.targets.iter().find(|(held, _)| *held == target)?.1.get(key).copied()
    }

    pub(crate) fn keep(&mut self, target: Target, new: Vec<(Key, Coded)>) {
        match self.targets.iter_mut().find(|(held, _)| *held == target) {
            Some((_, known)) => known.extend(new),
            None => self.targets.push((target, new.into_iter().collect())),
        }
    }
}
